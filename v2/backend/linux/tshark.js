/**
 * linux/tshark.js — NetVision V2
 * Linux-specific tshark binary discovery and actionable error hints.
 */

const fs = require("fs");
const { execSync } = require("child_process");

function findTsharkPath() {
  if (process.env.TSHARK_PATH && fs.existsSync(process.env.TSHARK_PATH)) {
    return process.env.TSHARK_PATH;
  }

  const candidates = ["/usr/bin/tshark", "/usr/local/bin/tshark"];
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }

  try {
    const out = execSync("which tshark", { encoding: "utf8" });
    const first = out.split(/\r?\n/)[0].trim();
    if (first && fs.existsSync(first)) return first;
  } catch (_) {}

  return null;
}

function getErrorHint(combinedLower) {
  if (combinedLower.includes("not found") || combinedLower.includes("enoent")) {
    return "Install tshark (Fedora: `sudo dnf install wireshark-cli`, Ubuntu/Debian: `sudo apt install tshark`).";
  }
  if (
    combinedLower.includes("permission") ||
    combinedLower.includes("you don't have permission") ||
    combinedLower.includes("operation not permitted")
  ) {
    return "Grant capture capabilities (`sudo setcap cap_net_raw,cap_net_admin+eip $(which tshark)`) or run the backend with `sudo`.";
  }
  if (
    combinedLower.includes("no such device") ||
    combinedLower.includes("does not exist")
  ) {
    return "The selected Linux network interface was not found. Pick an active adapter from the IF selector in the header.";
  }
  if (combinedLower.includes("some fields aren't valid") || combinedLower.includes("not valid")) {
    return "One or more tshark display fields are unsupported by your installed Wireshark/tshark version.";
  }
  return "Check the debug logs below, verify your capture interface, and click Retry Capture.";
}

module.exports = {
  findTsharkPath,
  getErrorHint
};
