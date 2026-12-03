/**
 * windows/network.js — NetVision V2
 * Windows-specific network interface inspection, default gateway lookup, and Mobile Hotspot detection.
 */

const os = require("os");
const { execSync } = require("child_process");

function getSubnetFromAddress(address) {
  if (!address || typeof address !== "string") return "192.168.137.";
  const parts = address.split(".");
  if (parts.length === 4) {
    return `${parts[0]}.${parts[1]}.${parts[2]}.`;
  }
  return address;
}

/**
 * Returns default IPv4 gateways on Windows via PowerShell Get-NetRoute (with route print fallback)
 */
function getDefaultGateways() {
  const gateways = [];
  try {
    const psCmd =
      "Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Select-Object NextHop, InterfaceAlias | ConvertTo-Json -Compress";
    const out = execSync(`powershell -NoProfile -NonInteractive -Command "${psCmd}"`, {
      encoding: "utf8",
      timeout: 3000,
      windowsHide: true
    }).trim();

    if (out) {
      let items = JSON.parse(out);
      if (!Array.isArray(items)) items = [items];
      for (const item of items) {
        if (item.NextHop && item.NextHop !== "0.0.0.0") {
          gateways.push({
            ip: item.NextHop,
            iface: item.InterfaceAlias || null
          });
        }
      }
    }
  } catch (_) {
    // Fallback to `route print -4`
    try {
      const out = execSync("route print -4", { encoding: "utf8", timeout: 2500, windowsHide: true });
      for (const line of out.split(/\r?\n/)) {
        const m = line.trim().match(/^0\.0\.0\.0\s+0\.0\.0\.0\s+(\d+\.\d+\.\d+\.\d+)/);
        if (m && m[1] !== "0.0.0.0") {
          gateways.push({ ip: m[1], iface: null });
        }
      }
    } catch (_) {}
  }
  return gateways;
}

/**
 * Returns all active non-internal IPv4 interfaces on Windows
 */
function getInterfaces() {
  const ifaces = os.networkInterfaces();
  const list = [];

  for (const [name, addrs] of Object.entries(ifaces)) {
    const lowerName = name.toLowerCase();
    const isVirtual =
      lowerName.includes("vethernet") ||
      lowerName.includes("wsl") ||
      lowerName.includes("virtualbox") ||
      lowerName.includes("vmware") ||
      lowerName.includes("loopback");

    for (const a of addrs) {
      if (a.family === "IPv4" && !a.internal) {
        const isWinHotspot =
          a.address.startsWith("192.168.137.") ||
          lowerName.startsWith("local area connection*");

        list.push({
          name,
          address: a.address,
          mac: a.mac,
          netmask: a.netmask,
          isVirtual,
          isHotspotCandidate: isWinHotspot
        });
      }
    }
  }

  return list;
}

/**
 * Auto-detects Windows Mobile Hotspot (192.168.137.x / Local Area Connection*);
 * otherwise falls back to the primary active adapter in "local" mode (monitoring this PC itself).
 */
function autoDetectNetwork() {
  const envIface = process.env.HOTSPOT_IFACE;
  const envSubnet = process.env.HOTSPOT_SUBNET;
  const ifaces = getInterfaces();
  const gateways = getDefaultGateways();
  const routerIps = gateways.map(g => g.ip);

  // 1. Explicit environment override
  if (envIface && envSubnet) {
    const match = ifaces.find(i => i.name.toLowerCase() === envIface.toLowerCase());
    return {
      platform: "win32",
      networkMode: "hotspot",
      isHotspotActive: true,
      iface: envIface,
      subnet: envSubnet.endsWith(".") ? envSubnet : `${envSubnet}.`,
      localIp: match ? match.address : `${envSubnet}1`,
      localMac: match ? match.mac : null,
      gatewayIp: match ? match.address : `${envSubnet}1`,
      routerIps
    };
  }

  // 2. Real Windows Mobile Hotspot (192.168.137.x or Local Area Connection*)
  const winHotspot =
    ifaces.find(i => i.address.startsWith("192.168.137.")) ||
    ifaces.find(i => i.name.toLowerCase().startsWith("local area connection*"));

  if (winHotspot) {
    return {
      platform: "win32",
      networkMode: "hotspot",
      isHotspotActive: true,
      iface: winHotspot.name,
      subnet: getSubnetFromAddress(winHotspot.address),
      localIp: winHotspot.address,
      localMac: winHotspot.mac,
      gatewayIp: winHotspot.address,
      routerIps
    };
  }

  // 3. No hotspot active -> pick the primary non-virtual active interface (prefer default route adapter)
  const primaryAlias = gateways[0]?.iface;
  const activeIface =
    (primaryAlias && ifaces.find(i => i.name.toLowerCase() === primaryAlias.toLowerCase())) ||
    ifaces.find(i => !i.isVirtual) ||
    ifaces[0];

  if (activeIface) {
    const gwForIface =
      gateways.find(g => g.iface && g.iface.toLowerCase() === activeIface.name.toLowerCase())?.ip ||
      gateways[0]?.ip ||
      null;

    return {
      platform: "win32",
      networkMode: "local",
      isHotspotActive: false,
      iface: activeIface.name,
      subnet: getSubnetFromAddress(activeIface.address),
      localIp: activeIface.address,
      localMac: activeIface.mac,
      gatewayIp: gwForIface || activeIface.address,
      routerIps
    };
  }

  // 4. Safe fallback
  return {
    platform: "win32",
    networkMode: "local",
    isHotspotActive: false,
    iface: "Wi-Fi",
    subnet: "192.168.137.",
    localIp: "192.168.137.1",
    localMac: null,
    gatewayIp: "192.168.137.1",
    routerIps: []
  };
}

module.exports = {
  getInterfaces,
  getDefaultGateways,
  getSubnetFromAddress,
  autoDetectNetwork
};
