/**
 * windows/tshark.js — NetVision V2
 * Windows-specific tshark.exe discovery and actionable error hints.
 */

const fs = require("fs");
const { execSync } = require("child_process");

function findTsharkPath() {
  if (process.env.TSHARK_PATH && fs.existsSync(process.env.TSHARK_PATH)) {
    return process.env.TSHARK_PATH;
  }

  const candidates = [
    "C:\\Program Files\\Wireshark\\tshark.exe",
    "C:\\Program Files (x86)\\Wireshark\\tshark.exe"
  ];
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }

  try {
    const out = execSync("where.exe tshark", { encoding: "utf8", windowsHide: true });
    const first = out.split(/\r?\n/)[0].trim();
    if (first && fs.existsSync(first)) return first;
  } catch (_) {}

  return null;
}

function getErrorHint(combinedLower) {
  if (combinedLower.includes("not found") || combinedLower.includes("enoent")) {
    return "Install Wireshark (including Npcap) from wireshark.org or set TSHARK_PATH to tshark.exe.";
  }
  if (
    combinedLower.includes("permission") ||
    combinedLower.includes("access is denied") ||
    combinedLower.includes("npcap")
  ) {
    return "Run NetVision as Administrator and ensure Npcap is installed (with WinPcap API-compatible mode enabled).";
  }
  if (
    combinedLower.includes("no such device") ||
    combinedLower.includes("does not exist") ||
    combinedLower.includes("cannot be found")
  ) {
    return "The selected Windows network adapter was not found. Pick an active adapter from the IF selector in the header.";
  }
  if (combinedLower.includes("some fields aren't valid") || combinedLower.includes("not valid")) {
    return "One or more tshark display fields are unsupported by your installed Wireshark/tshark version.";
  }
  return "Check the debug logs below, verify your capture adapter, and click Retry Capture.";
}

module.exports = {
  findTsharkPath,
  getErrorHint
};
