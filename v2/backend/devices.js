/**
 * devices.js — NetVision V2
 * Common OS-agnostic device registry, OUI vendor lookup, traffic & rate tracking.
 * Delegates OS-specific ARP/neighbor scanning and hostname resolution to ./windows or ./linux.
 */

const os = require("os");
const dns = require("dns");
const { driver, getLocalIps, getHostInfo, isClientIp } = require("./os-adapter");

let OUI_DB = {};
try {
  OUI_DB = require("./oui").OUI_DB || require("./oui");
} catch (_) {
  OUI_DB = {};
}

// Map<ip, Device>
const registry = new Map();
// Map<ip, bytesInCurrentSecond>
const rateAccumulator = new Map();

let networkContext = {
  networkMode: "local", // "hotspot" | "local"
  isHotspotActive: false,
  iface: null,
  subnet: "192.168.137.",
  localIp: null,
  localMac: null,
  gatewayIp: "192.168.137.1",
  routerIps: new Set()
};

let isScanning = false;
const listeners = {
  newDevice: [],
  deviceUpdate: []
};

const TYPE_ICONS = {
  phone: "📱",
  laptop: "💻",
  tablet: "📲",
  router: "📡",
  iot: "🔌",
  pc: "🖥️",
  tv: "📺",
  unknown: "📶"
};

function normalizeMac(mac) {
  if (!mac) return null;
  const clean = mac.replace(/[:-]/g, "").toLowerCase();
  if (clean.length !== 12) return null;
  return clean.match(/.{1,2}/g).join(":");
}

function lookupVendor(mac) {
  if (!mac) return { vendor: "Unknown Vendor", type: "unknown" };
  const prefix = mac.substring(0, 8).toLowerCase();
  if (OUI_DB[prefix]) {
    return OUI_DB[prefix];
  }

  // Check locally administered (randomized MAC)
  const firstByte = parseInt(mac.split(":")[0], 16);
  if (!isNaN(firstByte) && (firstByte & 0x02)) {
    return { vendor: "Randomized MAC (Private)", type: "phone" };
  }

  return { vendor: "Unknown Vendor", type: "unknown" };
}

function buildDeviceName(hostname, vendor, type, ip) {
  if (hostname && hostname !== "*" && hostname !== "Unknown" && hostname.length > 1) {
    return hostname.replace(/\.local$/i, "").replace(/\.lan$/i, "");
  }
  if (vendor && vendor !== "Unknown Vendor" && !vendor.includes("Randomized")) {
    const label = type === "phone" ? "Smartphone" : type === "laptop" ? "Laptop" : "Device";
    return `${vendor} ${label}`;
  }
  if (vendor && vendor.includes("Randomized")) {
    return `Private Client (${ip.split(".").pop()})`;
  }
  return `Host-${ip.split(".").pop()}`;
}

/**
 * Ensures THIS machine is registered and clearly labeled as "This Device" when in local mode
 * (i.e. when no hotspot is active and we are monitoring this machine's own adapter).
 */
function ensureSelfDevice() {
  if (networkContext.networkMode !== "local") return;

  const hostInfo = getHostInfo(networkContext.iface);
  const selfIp = networkContext.localIp || hostInfo.ip;
  if (!selfIp) return;

  const selfMac = normalizeMac(networkContext.localMac || hostInfo.mac);
  const { vendor } = lookupVendor(selfMac);
  const hostName = os.hostname() || hostInfo.hostname || "This Device";
  const now = Date.now();

  let existing = registry.get(selfIp);
  if (!existing) {
    const selfDevice = {
      ip: selfIp,
      mac: selfMac || "Local Adapter",
      hostname: hostName,
      vendor: vendor !== "Unknown Vendor" ? vendor : `${process.platform === "win32" ? "Windows" : "Linux"} Host`,
      type: "laptop",
      icon: "💻",
      name: `${hostName} (This Device)`,
      role: "this_device",
      isSelf: true,
      state: "Active",
      firstSeen: now,
      lastSeen: now,
      online: true,
      uploadBytes: 0,
      downloadBytes: 0,
      uploadPkts: 0,
      downloadPkts: 0,
      rateBps: 0,
      apps: {}
    };
    registry.set(selfIp, selfDevice);
    notifyListeners("newDevice", selfDevice);
  } else {
    existing.isSelf = true;
    existing.role = "this_device";
    existing.name = `${hostName} (This Device)`;
    existing.icon = "💻";
    existing.online = true;
    existing.lastSeen = now;
  }
}

/**
 * Checks whether an IP should be tracked as a remote client device
 */
function isAllowedClientIp(ip, subnet = networkContext.subnet) {
  const localIps = getLocalIps();
  return isClientIp(ip, subnet, {
    localIps,
    routerIps: networkContext.routerIps,
    gatewayIp: networkContext.gatewayIp
  });
}

function resolveAllHostnameWays(ip) {
  if (!ip) return;
  const dev = registry.get(ip);
  if (dev && dev.isSelf) return;

  // 1. OS-specific hostname resolution (Windows NetBIOS/PTR or Linux getent/host)
  driver.devices.resolveHostname(ip, networkContext.gatewayIp, (resolvedIp, host, source) => {
    updateDeviceHostname(resolvedIp, host, source);
  });

  // 2. Common Node.js reverse DNS lookup
  dns.reverse(ip, (err, hostnames) => {
    if (!err && hostnames && hostnames.length > 0) {
      updateDeviceHostname(ip, hostnames[0], "Node-DNS");
    }
  });
}

function updateDeviceHostname(ip, newHostname, source = "auto") {
  if (!ip || !newHostname) return;
  const cleanHost = newHostname.replace(/\.local$/i, "").replace(/\.lan$/i, "").trim();
  if (!cleanHost || cleanHost === ip || cleanHost === "*" || cleanHost.length <= 1) return;

  const dev = registry.get(ip);
  if (dev && !dev.isSelf) {
    if (!dev.hostname || dev.hostname.startsWith("Host-") || dev.hostname.startsWith("Private")) {
      dev.hostname = cleanHost;
      dev.name = buildDeviceName(cleanHost, dev.vendor, dev.type, ip);
      dev.hostSource = source;
      notifyListeners("deviceUpdate", dev);
    }
  }
}

function scan() {
  if (isScanning) return;
  isScanning = true;

  // In local mode (no hotspot), register this machine itself as "This Device"
  // and do NOT misclassify upstream routers or LAN neighbors as hotspot clients.
  if (networkContext.networkMode === "local") {
    ensureSelfDevice();
    isScanning = false;
    return;
  }

  // In hotspot mode, scan OS neighbor/ARP/DHCP tables for connected hotspot clients
  driver.devices.scanNeighbors(
    {
      subnet: networkContext.subnet,
      isAllowedClientIp
    },
    (discovered) => {
      const now = Date.now();

      for (const d of discovered) {
        let existing = registry.get(d.ip);
        if (!existing) {
          const { vendor, type } = lookupVendor(d.mac);
          const device = {
            ip: d.ip,
            mac: d.mac,
            hostname: d.hostname || null,
            vendor,
            type,
            icon: TYPE_ICONS[type] || "📶",
            name: buildDeviceName(d.hostname, vendor, type, d.ip),
            role: "client",
            isSelf: false,
            state: d.state || "Active",
            firstSeen: now,
            lastSeen: now,
            online: true,
            uploadBytes: 0,
            downloadBytes: 0,
            uploadPkts: 0,
            downloadPkts: 0,
            rateBps: 0,
            apps: {}
          };

          registry.set(d.ip, device);
          resolveAllHostnameWays(d.ip);
          notifyListeners("newDevice", device);
        } else {
          existing.lastSeen = now;
          existing.online = true;
          if (d.mac && (!existing.mac || existing.mac === "Unknown")) {
            existing.mac = d.mac;
            const { vendor, type } = lookupVendor(d.mac);
            existing.vendor = vendor;
            existing.type = type;
            existing.icon = TYPE_ICONS[type] || "📶";
            existing.name = buildDeviceName(existing.hostname, vendor, type, existing.ip);
          }
          if (d.hostname && (!existing.hostname || existing.hostname.startsWith("Host-"))) {
            existing.hostname = d.hostname;
            existing.name = buildDeviceName(d.hostname, existing.vendor, existing.type, existing.ip);
          }
        }
      }

      // Mark idle clients offline
      for (const [, dev] of registry.entries()) {
        if (!dev.isSelf && now - dev.lastSeen > 35_000) {
          dev.online = false;
        }
      }

      isScanning = false;
    }
  );
}

function recordTraffic(ip, bytes, direction, app = null) {
  if (!ip) return;

  let dev = registry.get(ip);

  if (!dev) {
    if (networkContext.networkMode === "local") {
      if (ip === networkContext.localIp) {
        ensureSelfDevice();
        dev = registry.get(ip);
      } else {
        // Ignore non-self IPs (like upstream router) in local mode
        return;
      }
    } else if (isAllowedClientIp(ip, networkContext.subnet)) {
      dev = {
        ip,
        mac: "Unknown",
        hostname: null,
        vendor: "Unknown Vendor",
        type: "unknown",
        icon: "📶",
        name: `Host-${ip.split(".").pop()}`,
        role: "client",
        isSelf: false,
        state: "Active",
        firstSeen: Date.now(),
        lastSeen: Date.now(),
        online: true,
        uploadBytes: 0,
        downloadBytes: 0,
        uploadPkts: 0,
        downloadPkts: 0,
        rateBps: 0,
        apps: {}
      };
      registry.set(ip, dev);
      resolveAllHostnameWays(ip);
      setTimeout(scan, 200);
    }
  }

  if (dev) {
    dev.lastSeen = Date.now();
    dev.online = true;
    if (direction === "upload") {
      dev.uploadBytes += bytes;
      dev.uploadPkts += 1;
    } else {
      dev.downloadBytes += bytes;
      dev.downloadPkts += 1;
    }

    rateAccumulator.set(ip, (rateAccumulator.get(ip) || 0) + bytes);

    if (app && app.name) {
      if (!dev.apps) dev.apps = {};
      if (!dev.apps[app.name]) {
        dev.apps[app.name] = {
          name: app.name,
          category: app.category,
          icon: app.icon,
          color: app.color,
          bytes: 0,
          packets: 0
        };
      }
      dev.apps[app.name].bytes += bytes;
      dev.apps[app.name].packets += 1;
    }
  }
}

function tickRates() {
  for (const [ip, dev] of registry.entries()) {
    dev.rateBps = rateAccumulator.get(ip) || 0;
  }
  rateAccumulator.clear();
}

function resetStats() {
  rateAccumulator.clear();
  for (const dev of registry.values()) {
    dev.uploadBytes = 0;
    dev.downloadBytes = 0;
    dev.uploadPkts = 0;
    dev.downloadPkts = 0;
    dev.rateBps = 0;
    dev.apps = {};
  }
}

function notifyListeners(event, data) {
  if (listeners[event]) {
    for (const cb of listeners[event]) {
      try { cb(data); } catch (_) {}
    }
  }
}

function setNetworkConfig(cfg = {}) {
  const modeChanged = cfg.networkMode && cfg.networkMode !== networkContext.networkMode;
  const subnetChanged = cfg.subnet && cfg.subnet !== networkContext.subnet;

  networkContext = {
    ...networkContext,
    ...cfg,
    routerIps: new Set(cfg.routerIps || Array.from(networkContext.routerIps))
  };

  if (modeChanged || subnetChanged) {
    registry.clear();
    rateAccumulator.clear();
  }

  if (networkContext.networkMode === "local") {
    ensureSelfDevice();
  }
}

function init(hotspotConfig) {
  setNetworkConfig(hotspotConfig);
  scan();
  setInterval(scan, 5000);
}

function setSubnet(subnet, gatewayIp = null) {
  if (subnet) {
    networkContext.subnet = subnet;
    if (gatewayIp) networkContext.gatewayIp = gatewayIp;
  }
}

function getAll() {
  return Array.from(registry.values()).sort((a, b) => {
    if (a.isSelf !== b.isSelf) return a.isSelf ? -1 : 1;
    if (a.online !== b.online) return a.online ? -1 : 1;
    const aTotal = (a.uploadBytes || 0) + (a.downloadBytes || 0);
    const bTotal = (b.uploadBytes || 0) + (b.downloadBytes || 0);
    return bTotal - aTotal;
  });
}

function on(event, cb) {
  if (listeners[event]) listeners[event].push(cb);
}

module.exports = {
  init,
  setNetworkConfig,
  setSubnet,
  recordTraffic,
  tickRates,
  resetStats,
  updateDeviceHostname,
  getAll,
  on,
  scan
};
