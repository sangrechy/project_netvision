/**
 * windows/devices.js — NetVision V2
 * Windows-specific neighbor scanning (PowerShell Get-NetNeighbor, arp -a)
 * and hostname resolution (nbtstat -A, Resolve-DnsName PTR, ping -a).
 */

const { exec } = require("child_process");

function normalizeMac(mac) {
  if (!mac) return null;
  const clean = mac.replace(/[:-]/g, "").toLowerCase();
  if (clean.length !== 12) return null;
  return clean.match(/.{1,2}/g).join(":");
}

/**
 * Scans Windows neighbor table using PowerShell Get-NetNeighbor with arp -a fallback
 */
function scanNeighbors({ subnet, isAllowedClientIp }, cb) {
  const psCmd = `Get-NetNeighbor -AddressFamily IPv4 | Where-Object { $_.IPAddress -like '${subnet}*' -and $_.State -ne 'Unreachable' -and $_.State -ne 'Incomplete' } | Select-Object -Property IPAddress, LinkLayerAddress, State | ConvertTo-Json -Compress`;

  exec(`powershell -NoProfile -NonInteractive -Command "${psCmd}"`, { timeout: 4000, windowsHide: true }, (err, stdout) => {
    if (!err && stdout && stdout.trim()) {
      try {
        let items = JSON.parse(stdout.trim());
        if (!Array.isArray(items)) items = [items];
        const found = items
          .filter(i => i.IPAddress && i.LinkLayerAddress && i.LinkLayerAddress.length >= 11 && isAllowedClientIp(i.IPAddress, subnet))
          .map(i => ({
            ip: i.IPAddress,
            mac: normalizeMac(i.LinkLayerAddress),
            state: i.State || "Reachable"
          }))
          .filter(i => !!i.mac);
        return cb(found);
      } catch (_) {}
    }

    // Fallback to `arp -a`
    exec("arp -a", { timeout: 3000, windowsHide: true }, (arpErr, arpOut) => {
      if (arpErr || !arpOut) return cb([]);
      const found = [];
      for (const line of arpOut.split(/\r?\n/)) {
        const m = line.trim().match(/^(\d+\.\d+\.\d+\.\d+)\s+([0-9a-f]{2}(?:-[0-9a-f]{2}){5})/i);
        if (m) {
          const ip = m[1];
          const mac = normalizeMac(m[2]);
          if (isAllowedClientIp(ip, subnet) && mac) {
            found.push({ ip, mac, state: "Reachable" });
          }
        }
      }
      cb(found);
    });
  });
}

/**
 * Resolves a device hostname on Windows using NetBIOS (nbtstat -A), DNS PTR, and ping -a
 */
function resolveHostname(ip, _gatewayIp, onResolved) {
  if (!ip) return;

  exec(`nbtstat -A ${ip}`, { timeout: 1500, windowsHide: true }, (nbErr, nbOut) => {
    if (!nbErr && nbOut) {
      for (const line of nbOut.split(/\r?\n/)) {
        const m = line.trim().match(/^([A-Za-z0-9_-]+)\s+<00>\s+UNIQUE/i);
        if (m && m[1] && !m[1].startsWith("__MSBROWSE__")) {
          onResolved(ip, m[1].trim(), "NetBIOS");
          return;
        }
      }
    }

    // Fallback: PowerShell Resolve-DnsName PTR or ping -a
    exec(
      `powershell -NoProfile -NonInteractive -Command "try { (Resolve-DnsName ${ip} -Type PTR -ErrorAction Stop).NameHost } catch { (ping -a -n 1 -w 250 ${ip} | Select-String 'Pinging') -replace '^.*Pinging\\s+','' -replace '\\s+\\[.*$','' }"`,
      { timeout: 1500, windowsHide: true },
      (err, stdout) => {
        if (!err && stdout && stdout.trim() && !stdout.toLowerCase().includes("error")) {
          const candidate = stdout.trim();
          if (candidate && candidate !== ip) {
            onResolved(ip, candidate, "DNS-PTR");
          }
        }
      }
    );
  });
}

module.exports = {
  scanNeighbors,
  resolveHostname
};
