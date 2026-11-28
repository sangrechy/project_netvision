/**
 * tshark.js — NetVision V2
 * Cross-platform packet capture manager with auto-detection and mock fallback.
 */

const { spawn, execSync } = require("child_process");
const readline = require("readline");
const fs = require("fs");
const path = require("path");
const { isWin, isLinux } = require("./os-adapter");
const mockGenerator = require("./mock-generator");

let tsharkProcess = null;
let currentMode = "idle"; // "tshark" | "mock" | "idle"
let currentIface = null;
let currentSubnet = "192.168.137.";
let lastError = null;
let onPacketCallback = null;
let onDeviceSeedCallback = null;
let onStatusChangeCallback = null;

function findTsharkPath() {
  if (process.env.TSHARK_PATH && fs.existsSync(process.env.TSHARK_PATH)) {
    return process.env.TSHARK_PATH;
  }

  if (isWin) {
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
  } else {
    const candidates = ["/usr/bin/tshark", "/usr/local/bin/tshark"];
    for (const p of candidates) {
      if (fs.existsSync(p)) return p;
    }
    try {
      const out = execSync("which tshark", { encoding: "utf8" });
      const first = out.split(/\r?\n/)[0].trim();
      if (first && fs.existsSync(first)) return first;
    } catch (_) {}
  }

  return null;
}

function emitStatusChange() {
  if (onStatusChangeCallback) {
    try {
      onStatusChangeCallback(getStatus());
    } catch (_) {}
  }
}

function start({ iface, subnet, onPacket, onDeviceSeed, onStatusChange, forceMock = false }) {
  stop();

  currentIface = iface;
  currentSubnet = subnet;
  lastError = null;
  onPacketCallback = onPacket;
  onDeviceSeedCallback = onDeviceSeed;
  onStatusChangeCallback = onStatusChange || null;

  const tsharkBin = findTsharkPath();

  if (forceMock || !tsharkBin) {
    currentMode = "mock";
    if (!tsharkBin && !forceMock) {
      lastError = "tshark binary not found — running in simulated mock mode";
    }
    console.log(`[Tshark] ${forceMock ? "Mock mode requested" : "tshark binary not found"}. Starting mock packet generator...`);
    mockGenerator.startMockStream(subnet, (pkt) => {
      if (onPacketCallback) onPacketCallback(pkt, false);
    }, onDeviceSeedCallback);
    emitStatusChange();
    return { mode: "mock", binary: null, iface };
  }

  console.log(`[Tshark] Found binary at: ${tsharkBin}`);
  console.log(`[Tshark] Capturing on interface: ${iface}`);

  const args = [
    "-i", iface,
    "-l",
    "-n",
    "-T", "ek",
    "-e", "frame.time_epoch",
    "-e", "frame.len",
    "-e", "ip.version",
    "-e", "ip.src",
    "-e", "ip.dst",
    "-e", "ip.proto",
    "-e", "ipv6.src",
    "-e", "ipv6.dst",
    "-e", "tcp.srcport",
    "-e", "tcp.dstport",
    "-e", "udp.srcport",
    "-e", "udp.dstport",
    "-e", "dns.flags",
    "-e", "dns.qry.name",
    "-e", "dns.resp.name",
    "-e", "dns.a",
    "-e", "dns.aaaa",
    "-e", "tls.handshake.extensions_server_name",
    "-e", "tls.record.content_type",
    "-e", "tls.record.version",
    "-e", "quic.handshake.extensions_server_name",
    "-e", "http.host",
    "-e", "http.request.uri",
    "-e", "http.request.method",
    "-e", "dhcp.option.hostname"
  ];

  const startedAt = Date.now();
  let stderrBuf = "";

  try {
    const proc = spawn(tsharkBin, args, {
      windowsHide: true,
      stdio: ["ignore", "pipe", "pipe"]
    });
    tsharkProcess = proc;
    currentMode = "tshark";

    const rl = readline.createInterface({
      input: proc.stdout,
      terminal: false
    });

    rl.on("line", (line) => {
      if (!line || !line.trim()) return;
      if (onPacketCallback) {
        onPacketCallback(line, true);
      }
    });

    proc.stderr.on("data", (chunk) => {
      const msg = chunk.toString();
      stderrBuf += msg;
      if (msg.toLowerCase().includes("error") || msg.toLowerCase().includes("permission denied") || msg.toLowerCase().includes("doesn't have permission")) {
        console.warn(`[Tshark Stderr]: ${msg.trim()}`);
      }
    });

    proc.on("error", (err) => {
      if (tsharkProcess !== proc) return;
      lastError = `tshark failed to start (${err.message}) — falling back to mock mode`;
      console.error(`[Tshark Error]: ${err.message}. Falling back to mock generator.`);
      tsharkProcess = null;
      fallbackToMock();
    });

    proc.on("close", (code) => {
      if (tsharkProcess !== proc) return;
      tsharkProcess = null;
      const elapsed = Date.now() - startedAt;
      console.log(`[Tshark] Process exited with code ${code} after ${elapsed}ms`);

      if (currentMode === "tshark") {
        // If tshark failed quickly (e.g. missing capture permissions or invalid interface), fallback to mock
        if (code !== 0 && elapsed < 4000) {
          const reason = stderrBuf.trim().split(/\r?\n/).find(l => l.toLowerCase().includes("error") || l.toLowerCase().includes("permission") || l.toLowerCase().includes("no such device")) || `exited with code ${code}`;
          lastError = `tshark ${reason} — switched to simulated mock mode`;
          console.warn(`[Tshark] ${lastError}`);
          fallbackToMock();
        } else {
          currentMode = "idle";
          emitStatusChange();
        }
      }
    });

    emitStatusChange();
    return { mode: "tshark", binary: tsharkBin, iface };
  } catch (err) {
    lastError = `tshark spawn exception (${err.message}) — switched to mock mode`;
    console.error(`[Tshark Spawn Exception]: ${err.message}. Falling back to mock.`);
    fallbackToMock();
    return { mode: "mock", binary: null, iface };
  }
}

function fallbackToMock() {
  currentMode = "mock";
  mockGenerator.startMockStream(currentSubnet, (pkt) => {
    if (onPacketCallback) onPacketCallback(pkt, false);
  }, onDeviceSeedCallback);
  emitStatusChange();
}

function stop() {
  if (tsharkProcess) {
    const proc = tsharkProcess;
    tsharkProcess = null;
    try {
      proc.kill();
    } catch (_) {}
  }
  mockGenerator.stopMockStream();
  currentMode = "idle";
}

function getStatus() {
  return {
    running: currentMode !== "idle",
    mode: currentMode,
    iface: currentIface,
    subnet: currentSubnet,
    hasTsharkBinary: !!findTsharkPath(),
    lastError
  };
}

module.exports = {
  findTsharkPath,
  start,
  stop,
  getStatus
};
