/**
 * os-adapter.js — NetVision V2
 * Thin cross-platform dispatcher that delegates OS-specific operations
 * to ./windows or ./linux drivers.
 */

const os = require("os");

const isWin = process.platform === "win32";
const isLinux = process.platform === "linux";

const driver = isWin ? require("./windows") : require("./linux");

/**
 * Returns a Set of all IPv4 addresses belonging to THIS machine
 */
function getLocalIps() {
  const ips = new Set();
  const ifaces = os.networkInterfaces();
  for (const addrs of Object.values(ifaces)) {
    for (const a of addrs) {
      if (a.family === "IPv4" && !a.internal) {
        ips.add(a.address);
      }
    }
  }
  return ips;
}

/**
 * Returns metadata about this machine itself
 */
function getHostInfo(ifaceName) {
  const ifaces = driver.network.getInterfaces();
  const match = ifaceName
    ? ifaces.find(i => i.name.toLowerCase() === ifaceName.toLowerCase())
    : ifaces.find(i => !i.isVirtual) || ifaces[0];

  return {
    hostname: os.hostname() || "This-Device",
    ip: match ? match.address : null,
    mac: match ? match.mac : null,
    iface: match ? match.name : ifaceName || null
  };
}

/**
 * Checks whether an IPv4 address is a remote client on `subnet`,
 * strictly excluding network (.0), broadcast (.255), local machine IPs, and upstream routers.
 */
function isClientIp(ip, subnet, { localIps = null, routerIps = null, gatewayIp = null } = {}) {
  if (!ip || !subnet || !ip.startsWith(subnet)) return false;

  const parts = ip.split(".");
  if (parts.length !== 4) return false;
  const lastOctet = parts[3];
  if (lastOctet === "0" || lastOctet === "255") return false;

  if (gatewayIp && ip === gatewayIp) return false;
  if (localIps && localIps.has(ip)) return false;
  if (routerIps && routerIps.has(ip)) return false;

  return true;
}

module.exports = {
  isWin,
  isLinux,
  driver,
  getInterfaces: () => driver.network.getInterfaces(),
  getDefaultGateways: () => driver.network.getDefaultGateways(),
  getSubnetFromAddress: (addr) => driver.network.getSubnetFromAddress(addr),
  autoDetectHotspot: () => driver.network.autoDetectNetwork(),
  getLocalIps,
  getHostInfo,
  isClientIp
};
