/**
 * server.js — NetVision V2
 * Unified Cross-Platform Server (Windows & Linux)
 * Passive Hotspot Traffic Intelligence Dashboard
 */

const express = require("express");
const http = require("http");
const { Server } = require("socket.io");
const cors = require("cors");
const path = require("path");
const fs = require("fs");

const { isWin, isLinux, autoDetectHotspot, getInterfaces } = require("./os-adapter");
const devices = require("./devices");
const tshark = require("./tshark");
const parser = require("./parser");
const { setupSockets, startCapture, stopActiveRecording, getConfig } = require("./sockets");

// ── Configuration ─────────────────────────────────────────────────────────────
const PORT = process.env.PORT || 3001;

const detected = autoDetectHotspot();
const HOTSPOT_IFACE = process.env.HOTSPOT_IFACE || detected.iface;
const HOTSPOT_SUBNET = process.env.HOTSPOT_SUBNET || detected.subnet;
const GATEWAY_IP = detected.gatewayIp;
const NETWORK_MODE = detected.networkMode || "local";

console.log(`
\x1b[36m╔══════════════════════════════════════════════════════════════╗
║                    NetVision V2 Server                       ║
║       Neumorphic Cross-Platform Network Intelligence        ║
╠══════════════════════════════════════════════════════════════╣
║  Platform     : ${(process.platform + (isWin ? " (Windows)" : isLinux ? " (Linux)" : "")).padEnd(44)}║
║  Port         : ${String(PORT).padEnd(44)}║
║  Network Mode : ${(NETWORK_MODE === "hotspot" ? "Hotspot Active" : "Local Device (No Hotspot)").padEnd(44)}║
║  Interface    : ${String(HOTSPOT_IFACE).padEnd(44)}║
║  Subnet       : ${String(HOTSPOT_SUBNET).padEnd(44)}║
║  Local IP     : ${String(detected.localIp || GATEWAY_IP).padEnd(44)}║
║  Gateway IP   : ${String(GATEWAY_IP).padEnd(44)}║
║  Capture Mode : ${"Native Tshark Live Capture".padEnd(44)}║
╚══════════════════════════════════════════════════════════════╝\x1b[0m
`);

// ── Express & Socket.IO Setup ─────────────────────────────────────────────────
const app = express();
const server = http.createServer(app);

app.use(cors());
app.use(express.json());

// Static downloads for capture recordings
const recordingsDir = path.join(__dirname, "recordings");
app.use("/recordings", express.static(recordingsDir));

// API Routes
app.get("/api/health", (req, res) => {
  res.json({
    status: "ok",
    version: "2.0.0",
    platform: process.platform,
    uptimeSec: Math.floor(process.uptime()),
    tsharkStatus: tshark.getStatus()
  });
});

app.get("/api/debug", (req, res) => {
  res.json({
    version: "2.0.0",
    platform: process.platform,
    nodeVersion: process.version,
    uptimeSec: Math.floor(process.uptime()),
    config: getConfig(),
    interfaces: getInterfaces(),
    parser: parser.getParserStats(),
    tshark: tshark.getDebugInfo()
  });
});

app.get("/api/interfaces", (req, res) => {
  const cfg = getConfig();
  res.json({
    currentIface: cfg.iface,
    currentSubnet: cfg.subnet,
    currentGatewayIp: cfg.gatewayIp,
    interfaces: getInterfaces()
  });
});

app.get("/api/recordings", (req, res) => {
  try {
    if (!fs.existsSync(recordingsDir)) return res.json([]);
    const files = fs.readdirSync(recordingsDir)
      .filter(file => file.endsWith(".json") || file.endsWith(".csv"))
      .map(file => {
        const stats = fs.statSync(path.join(recordingsDir, file));
        return {
          name: file,
          size: stats.size,
          createdAt: stats.mtime,
          url: `/recordings/${encodeURIComponent(file)}`
        };
      });
    res.json(files.sort((a, b) => new Date(b.createdAt) - new Date(a.createdAt)));
  } catch (err) {
    res.status(500).json({ error: err.message });
  }
});

app.delete("/api/recordings/:filename", (req, res) => {
  try {
    const safeName = path.basename(req.params.filename || "");
    if (!safeName || (!safeName.endsWith(".json") && !safeName.endsWith(".csv"))) {
      return res.status(400).json({ error: "Invalid recording filename" });
    }
    const targetPath = path.join(recordingsDir, safeName);
    if (!fs.existsSync(targetPath)) {
      return res.status(404).json({ error: "Recording not found" });
    }
    fs.unlinkSync(targetPath);
    res.json({ deleted: safeName });
  } catch (err) {
    res.status(500).json({ error: err.message });
  }
});

// Serve built frontend in production if dist/ exists
const frontendDistDir = path.join(__dirname, "..", "frontend", "dist");
if (fs.existsSync(frontendDistDir)) {
  app.use(express.static(frontendDistDir));
  app.get("*", (req, res, next) => {
    if (req.path.startsWith("/api/") || req.path.startsWith("/recordings/") || req.path.startsWith("/socket.io/")) {
      return next();
    }
    res.sendFile(path.join(frontendDistDir, "index.html"));
  });
}

const io = new Server(server, {
  cors: {
    origin: "*",
    methods: ["GET", "POST"]
  }
});

// ── Start Subsystems ─────────────────────────────────────────────────────────
const hotspotConfig = {
  iface: HOTSPOT_IFACE,
  subnet: HOTSPOT_SUBNET,
  gatewayIp: GATEWAY_IP,
  localIp: detected.localIp || GATEWAY_IP,
  localMac: detected.localMac || null,
  networkMode: NETWORK_MODE,
  isHotspotActive: !!detected.isHotspotActive,
  routerIps: detected.routerIps || [],
  platform: process.platform
};

// Initialize device tracker
devices.init(hotspotConfig);

// Setup WebSockets hub
setupSockets(io, hotspotConfig);

// Start live packet capture via tshark
startCapture(HOTSPOT_IFACE, HOTSPOT_SUBNET);

// ── Server Listen ─────────────────────────────────────────────────────────────
server.listen(PORT, () => {
  console.log(`\x1b[32m✔ NetVision V2 Backend listening on http://localhost:${PORT}\x1b[0m\n`);
});

// Graceful shutdown
function shutdown() {
  console.log("\n[Server] Shutting down NetVision V2 gracefully...");
  stopActiveRecording();
  tshark.stop();
  process.exit(0);
}

process.on("SIGINT", shutdown);
process.on("SIGTERM", shutdown);
