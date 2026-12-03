/**
 * linux/network.js — NetVision V2
 * Linux-specific network interface inspection, default gateway lookup, and hotspot detection.
 */

const os = require("os");
const { execSync } = require("child_process");

function getSubnetFromAddress(address) {
  if (!address || typeof address !== "string") return "10.42.0.";
  const parts = address.split(".");
  if (parts.length === 4) {
    return `${parts[0]}.${parts[1]}.${parts[2]}.`;
  }
  return address;
}

/**
 * Returns default gateway IPv4 addresses (and their interface) via `ip route show default`
 */
function getDefaultGateways() {
  const gateways = [];
  try {
    const out = execSync("ip -4 route show default", { encoding: "utf8", timeout: 2000 });
    for (const line of out.split("\n")) {
      const viaMatch = line.match(/\bvia\s+(\d+\.\d+\.\d+\.\d+)/);
      const devMatch = line.match(/\bdev\s+(\S+)/);
      if (viaMatch) {
        gateways.push({
          ip: viaMatch[1],
          iface: devMatch ? devMatch[1] : null
        });
      }
    }
  } catch (_) {}
  return gateways;
}

/**
 * Checks whether a Linux wireless interface is currently operating in AP (hotspot) mode
 */
function isInterfaceInApMode(ifaceName) {
  try {
    const out = execSync(`iw dev ${ifaceName} info 2>/dev/null`, { encoding: "utf8", timeout: 1500 });
    return /\btype\s+AP\b/i.test(out);
  } catch (_) {
    return false;
  }
}

/**
 * Returns all active non-internal IPv4 interfaces on Linux
 */
function getInterfaces() {
  const ifaces = os.networkInterfaces();
  const list = [];

  for (const [name, addrs] of Object.entries(ifaces)) {
    // Skip virtual docker/bridge/tun/veth adapters unless explicitly needed
    const isVirtual = /^(docker|br-|veth|virbr|tun|tap|lo)/i.test(name);
    for (const a of addrs) {
      if (a.family === "IPv4" && !a.internal) {
        const isNmHotspot = a.address.startsWith("10.42.");
        const isApName = /^ap\d*/i.test(name);
        const isApMode = !isVirtual && (isNmHotspot || isApName || isInterfaceInApMode(name));

        list.push({
          name,
          address: a.address,
          mac: a.mac,
          netmask: a.netmask,
          isVirtual,
          isHotspotCandidate: isApMode
        });
      }
    }
  }

  return list;
}

/**
 * Auto-detects whether a Linux hotspot is active; otherwise falls back to the active local adapter
 * in "local" mode (monitoring this machine itself).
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
      platform: "linux",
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

  // 2. Real active Linux hotspot (10.42.x.x or interface in AP mode)
  const hotspotIface = ifaces.find(i => i.isHotspotCandidate);
  if (hotspotIface) {
    return {
      platform: "linux",
      networkMode: "hotspot",
      isHotspotActive: true,
      iface: hotspotIface.name,
      subnet: getSubnetFromAddress(hotspotIface.address),
      localIp: hotspotIface.address,
      localMac: hotspotIface.mac,
      gatewayIp: hotspotIface.address,
      routerIps
    };
  }

  // 3. No hotspot active -> pick the primary non-virtual active interface (prefer default route dev)
  const primaryDev = gateways[0]?.iface;
  const activeIface =
    (primaryDev && ifaces.find(i => i.name === primaryDev)) ||
    ifaces.find(i => !i.isVirtual) ||
    ifaces[0];

  if (activeIface) {
    const gwForIface = gateways.find(g => g.iface === activeIface.name)?.ip || null;
    return {
      platform: "linux",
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
    platform: "linux",
    networkMode: "local",
    isHotspotActive: false,
    iface: "wlan0",
    subnet: "10.42.0.",
    localIp: "10.42.0.1",
    localMac: null,
    gatewayIp: "10.42.0.1",
    routerIps: []
  };
}

module.exports = {
  getInterfaces,
  getDefaultGateways,
  getSubnetFromAddress,
  autoDetectNetwork
};
