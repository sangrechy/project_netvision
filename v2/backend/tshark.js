/**
 * tshark.js — NetVision V2
 * Cross-platform live packet capture manager with structured error & debug diagnostics.
 */

const { spawn } = require("child_process");
const readline = require("readline");
const { driver } = require("./os-adapter");

const MAX_DEBUG_LOGS = 100;

let tsharkProcess = null;
let currentMode = "idle"; // "tshark" | "idle" | "error"
let currentIface = null;
let currentSubnet = "192.168.137.";
let currentBinary = null;
let lastCommand = null;
let lastError = null;
let lastExitCode = null;
let startedAt = null;
let linesRead = 0;

let onPacketCallback = null;
let onStatusChangeCallback = null;
let onErrorCallback = null;
let onDebugLogCallback = null;

// Ring buffer of capture debug logs
const debugLogs = [];

function pushLog(level, message, details = null) {
  const entry = {
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    timestamp: Date.now(),
    level, // "info" | "warn" | "error"
    message,
    details
  };
  debugLogs.unshift(entry);
  if (debugLogs.length > MAX_DEBUG_LOGS) {
    debugLogs.pop();
  }
  if (onDebugLogCallback) {
    try { onDebugLogCallback(entry); } catch (_) {}
  }
  return entry;
}

function findTsharkPath() {
  return driver.tshark.findTsharkPath();
}

function buildErrorDiagnostic({ code, stderr = "", message = "" }) {
  const combined = `${message}\n${stderr}`.toLowerCase();
  const hint = driver.tshark.getErrorHint(combined);

  return {
    code: code ?? null,
    message: message || "tshark capture failed",
    stderr: stderr.trim() || null,
    hint,
    command: lastCommand,
    timestamp: Date.now()
  };
}

function emitStatusChange() {
  if (onStatusChangeCallback) {
    try { onStatusChangeCallback(getStatus()); } catch (_) {}
  }
}

function emitError(errObj) {
  lastError = errObj;
  currentMode = "error";
  pushLog("error", errObj.message, errObj.stderr || errObj.hint);
  if (onErrorCallback) {
    try { onErrorCallback(errObj); } catch (_) {}
  }
  emitStatusChange();
}

function start({ iface, subnet, onPacket, onStatusChange, onError, onDebugLog }) {
  stop();

  currentIface = iface;
  currentSubnet = subnet;
  lastError = null;
  lastExitCode = null;
  linesRead = 0;

  onPacketCallback = onPacket || null;
  onStatusChangeCallback = onStatusChange || null;
  onErrorCallback = onError || null;
  onDebugLogCallback = onDebugLog || null;

  const tsharkBin = findTsharkPath();
  currentBinary = tsharkBin;

  if (!tsharkBin) {
    const diag = buildErrorDiagnostic({
      code: "ENOENT",
      message: "tshark binary not found in system PATH"
    });
    console.error(`[Tshark Error] ${diag.message}. ${diag.hint}`);
    emitError(diag);
    return { mode: "error", binary: null, iface, error: diag };
  }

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
    "-e", "quic.version",
    "-e", "http.host",
    "-e", "http.request.uri",
    "-e", "http.request.method",
    "-e", "dhcp.option.hostname"
  ];

  lastCommand = `${tsharkBin} ${args.join(" ")}`;
  startedAt = Date.now();
  let stderrBuf = "";

  console.log(`[Tshark] Starting capture on "${iface}" using ${tsharkBin}`);
  pushLog("info", `Starting tshark capture on interface "${iface}"`, tsharkBin);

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
      linesRead += 1;
      if (onPacketCallback) {
        onPacketCallback(line);
      }
    });

    proc.stderr.on("data", (chunk) => {
      const msg = chunk.toString();
      stderrBuf += msg;
      const trimmed = msg.trim();
      if (!trimmed) return;

      const lower = trimmed.toLowerCase();
      if (
        lower.includes("error") ||
        lower.includes("permission") ||
        lower.includes("not valid") ||
        lower.includes("no such device") ||
        lower.includes("failed")
      ) {
        console.error(`[Tshark Stderr]: ${trimmed}`);
        pushLog("error", "tshark stderr", trimmed);
      } else {
        console.log(`[Tshark Info]: ${trimmed}`);
        pushLog("info", trimmed);
      }
    });

    proc.on("error", (err) => {
      if (tsharkProcess !== proc) return;
      tsharkProcess = null;
      const diag = buildErrorDiagnostic({
        code: err.code || "SPAWN_ERROR",
        message: `Failed to spawn tshark: ${err.message}`,
        stderr: stderrBuf
      });
      console.error(`[Tshark Error]: ${diag.message}`);
      emitError(diag);
    });

    proc.on("close", (code, signal) => {
      if (tsharkProcess !== proc) return;
      tsharkProcess = null;
      lastExitCode = code;
      const elapsed = Date.now() - startedAt;

      console.log(`[Tshark] Process exited (code=${code}, signal=${signal || "none"}) after ${elapsed}ms`);

      if (currentMode === "tshark") {
        if (code !== 0) {
          const firstErrLine = stderrBuf
            .trim()
            .split(/\r?\n/)
            .find((l) => l.trim() && !l.startsWith("Capturing on")) || `tshark exited unexpectedly with code ${code}`;

          const diag = buildErrorDiagnostic({
            code,
            message: firstErrLine.trim(),
            stderr: stderrBuf
          });
          emitError(diag);
        } else {
          currentMode = "idle";
          pushLog("info", `Capture stopped cleanly (exit code 0)`);
          emitStatusChange();
        }
      }
    });

    emitStatusChange();
    return { mode: "tshark", binary: tsharkBin, iface };
  } catch (err) {
    const diag = buildErrorDiagnostic({
      code: err.code || "SPAWN_EXCEPTION",
      message: `Exception launching tshark: ${err.message}`,
      stderr: stderrBuf
    });
    console.error(`[Tshark Spawn Exception]: ${diag.message}`);
    emitError(diag);
    return { mode: "error", binary: tsharkBin, iface, error: diag };
  }
}

function stop() {
  if (tsharkProcess) {
    const proc = tsharkProcess;
    tsharkProcess = null;
    currentMode = "idle";
    try {
      proc.kill();
      pushLog("info", "Capture stopped by user");
    } catch (_) {}
  } else if (currentMode !== "error") {
    currentMode = "idle";
  }
}

function clearDebugLogs() {
  debugLogs.length = 0;
}

function getStatus() {
  return {
    running: currentMode === "tshark",
    mode: currentMode, // "tshark" | "idle" | "error"
    iface: currentIface,
    subnet: currentSubnet,
    pid: tsharkProcess ? tsharkProcess.pid : null,
    binary: currentBinary || findTsharkPath(),
    hasTsharkBinary: !!(currentBinary || findTsharkPath()),
    linesRead,
    lastExitCode,
    startedAt,
    lastError
  };
}

function getDebugInfo() {
  return {
    status: getStatus(),
    command: lastCommand,
    logs: debugLogs.slice(0, MAX_DEBUG_LOGS)
  };
}

module.exports = {
  findTsharkPath,
  start,
  stop,
  getStatus,
  getDebugInfo,
  clearDebugLogs,
  pushLog
};
