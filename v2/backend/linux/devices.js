/**
 * linux/devices.js — NetVision V2
 * Linux-specific neighbor scanning (/proc/net/arp, ip neigh, dnsmasq DHCP leases)
 * and hostname resolution (getent hosts, host command).
 */

const { exec } = require("child_process");
const fs = require("fs");
const path = require("path");

function normalizeMac(mac) {
  if (!mac) return null;
  const clean = mac.replace(/[:-]/g, "").toLowerCase();
  if (clean.length !== 12) return null;
  return clean.match(/.{1,2}/g).join(":");
}

/**
 * Reads dnsmasq DHCP lease files created by NetworkManager / hostapd
 */
function readDhcpLeases() {
  const hostnames = new Map();
  try {
    const leaseFiles = [
      "/var/lib/misc/dnsmasq.leases",
      "/var/lib/dnsmasq/dnsmasq.leases",
      "/tmp/dhcp.leases"
    ];
    const nmDir = "/var/lib/NetworkManager";
    if (fs.existsSync(nmDir)) {
      const files = fs.readdirSync(nmDir).filter(f => f.startsWith("dnsmasq-") && f.endsWith(".leases"));
      for (const f of files) leaseFiles.push(path.join(nmDir, f));
    }

    for (const lf of leaseFiles) {
      if (fs.existsSync(lf)) {
        const content = fs.readFileSync(lf, "utf8");
        for (const line of content.split("\n")) {
          const parts = line.trim().split(/\s+/);
          // <timestamp> <mac> <ip> <hostname>
          if (parts.length >= 4 && parts[3] !== "*") {
            hostnames.set(parts[2], parts[3]);
          }
        }
      }
    }
  } catch (_) {}
  return hostnames;
}

/**
 * Scans Linux ARP / neighbor tables for devices on the given subnet
 */
function scanNeighbors({ subnet, isAllowedClientIp }, cb) {
  const found = [];
  const hostnames = readDhcpLeases();

  fs.readFile("/proc/net/arp", "utf8", (err, data) => {
    if (!err && data) {
      const lines = data.split("\n").slice(1);
      for (const line of lines) {
        const parts = line.trim().split(/\s+/);
        if (parts.length >= 4) {
          const ip = parts[0];
          const flags = parts[2];
          const mac = normalizeMac(parts[3]);
          if (flags !== "0x0" && isAllowedClientIp(ip, subnet) && mac) {
            found.push({
              ip,
              mac,
              hostname: hostnames.get(ip) || null,
              state: "Reachable"
            });
          }
        }
      }
      return cb(found);
    }

    // Fallback to `ip neigh show`
    exec("ip neigh show", { timeout: 3000 }, (ipErr, ipOut) => {
      if (ipErr || !ipOut) return cb([]);
      for (const line of ipOut.split("\n")) {
        const m = line.trim().match(/^(\d+\.\d+\.\d+\.\d+)\s+dev\s+\S+\s+lladdr\s+([0-9a-f]{2}(?::[0-9a-f]{2}){5})/i);
        if (m) {
          const ip = m[1];
          const mac = normalizeMac(m[2]);
          if (isAllowedClientIp(ip, subnet) && mac) {
            found.push({
              ip,
              mac,
              hostname: hostnames.get(ip) || null,
              state: "Reachable"
            });
          }
        }
      }
      cb(found);
    });
  });
}

/**
 * Resolves a device hostname on Linux using getent hosts and local DNS server
 */
function resolveHostname(ip, gatewayIp, onResolved) {
  if (!ip) return;

  exec(`getent hosts ${ip} | awk '{print $2}'`, { timeout: 1500 }, (err, stdout) => {
    if (!err && stdout && stdout.trim()) {
      onResolved(ip, stdout.trim(), "getent");
      return;
    }

    if (gatewayIp) {
      exec(
        `host ${ip} ${gatewayIp} 2>/dev/null | grep "domain name pointer" | awk '{print $NF}' | sed 's/\\.$//'`,
        { timeout: 1500 },
        (hErr, hOut) => {
          if (!hErr && hOut && hOut.trim()) {
            onResolved(ip, hOut.trim(), "DNS-Host");
          }
        }
      );
    }
  });
}

module.exports = {
  scanNeighbors,
  resolveHostname
};
