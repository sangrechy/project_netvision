/**
 * sockets.js — NetVision V2
 * WebSocket hub, packet streaming, live stats aggregation, App-grouping, and recording manager.
 */

const fs = require("fs");
const path = require("path");
const parser = require("./parser");
const devices = require("./devices");
const tshark = require("./tshark");
const { getInterfaces, getSubnetFromAddress } = require("./os-adapter");

let ioInstance = null;
let currentConfig = {
  iface: "auto",
  subnet: "192.168.137.",
  gatewayIp: "192.168.137.1",
  platform: process.platform
};

// Global protocol & app statistics
const stats = {
  totalPackets: 0,
  uploadBytes: 0,
  downloadBytes: 0,
  protocols: {
    DNS: 0,
    TLS: 0,
    QUIC: 0,
    HTTP: 0,
    HTTP2: 0,
    TCP: 0,
    UDP: 0,
    DHCP: 0,
    ICMP: 0,
    OTHER: 0
  },
  packetsPerSec: 0,
  bytesPerSec: 0
};

// Map<appName, { name, category, icon, color, uploadBytes, downloadBytes, totalBytes, packetCount, activeClients, lastSeen }>
const appRegistry = new Map();

// Rate tracking
let ratePktCount = 0;
let rateByteCount = 0;
let packetBatch = [];

// Recording state
let activeRecording = null;
const RECORDINGS_DIR = path.join(__dirname, "recordings");
if (!fs.existsSync(RECORDINGS_DIR)) {
  fs.mkdirSync(RECORDINGS_DIR, { recursive: true });
}

function getRecordingSnapshot() {
  if (!activeRecording) return null;
  return {
    recording: true,
    filename: activeRecording.filename,
    format: activeRecording.format,
    count: activeRecording.count,
    startTime: activeRecording.startTime
  };
}

function stopActiveRecording() {
  if (!activeRecording) return null;
  const rec = activeRecording;
  activeRecording = null;

  if (rec.format === "json") {
    rec.stream.write("\n]");
  }
  rec.stream.end();
  console.log(`[Recording] Stopped: ${rec.filename} (${rec.count} packets)`);

  const payload = {
    recording: false,
    filename: rec.filename,
    format: rec.format,
    count: rec.count,
    size: fs.existsSync(rec.filepath) ? fs.statSync(rec.filepath).size : 0
  };
  if (ioInstance) {
    ioInstance.emit("recording_status", payload);
  }
  return payload;
}

function setupSockets(io, initialConfig) {
  ioInstance = io;
  currentConfig = { ...currentConfig, ...initialConfig };
  parser.setNetworkContext(currentConfig);

  // Wire packet parser host discovery into device manager
  parser.setHostDiscoveredCallback((ip, hostname, source) => {
    devices.updateDeviceHostname(ip, hostname, source);
  });

  // Listen to device updates
  devices.on("newDevice", (dev) => {
    io.emit("device_new", dev);
  });
  devices.on("deviceUpdate", (dev) => {
    io.emit("device_update", dev);
  });

  io.on("connection", (socket) => {
    console.log(`[Socket] Client connected: ${socket.id}`);

    // Send initial snapshot
    socket.emit("init", {
      config: currentConfig,
      interfaces: getInterfaces(),
      status: tshark.getStatus(),
      debug: tshark.getDebugInfo(),
      stats,
      appStats: getSortedAppStats(),
      devices: devices.getAll(),
      recording: getRecordingSnapshot()
    });

    socket.on("toggle_capture", (data) => {
      const running = data?.start ?? !tshark.getStatus().running;
      if (running) {
        startCapture(currentConfig.iface, currentConfig.subnet);
      } else {
        tshark.stop();
        io.emit("status_change", tshark.getStatus());
      }
    });

    socket.on("retry_capture", () => {
      console.log(`[Socket] Retrying capture on interface: ${currentConfig.iface}`);
      startCapture(currentConfig.iface, currentConfig.subnet);
    });

    socket.on("clear_debug_logs", () => {
      tshark.clearDebugLogs();
      io.emit("debug_info", tshark.getDebugInfo());
    });

    socket.on("change_interface", (data) => {
      if (data && data.iface) {
        const ifaces = getInterfaces();
        const match = ifaces.find(i => i.name === data.iface);
        currentConfig.iface = data.iface;
        if (match && match.address) {
          currentConfig.subnet = getSubnetFromAddress(match.address);
          currentConfig.localIp = match.address;
          currentConfig.localMac = match.mac || null;
          currentConfig.isHotspotActive = !!match.isHotspotCandidate;
          currentConfig.networkMode = match.isHotspotCandidate ? "hotspot" : "local";
          currentConfig.gatewayIp = match.address;
        }
        devices.setNetworkConfig(currentConfig);
        parser.setNetworkContext(currentConfig);
        console.log(`[Socket] Switching interface to: ${data.iface} (mode: ${currentConfig.networkMode}, subnet: ${currentConfig.subnet})`);
        startCapture(currentConfig.iface, currentConfig.subnet);
        io.emit("config_change", currentConfig);
        io.emit("devices", devices.getAll());
      }
    });

    socket.on("change_subnet", (data) => {
      if (data && data.subnet) {
        let normalized = String(data.subnet).trim().replace(/\*+$/, "");
        if (normalized && !normalized.endsWith(".")) {
          normalized += ".";
        }
        if (normalized) {
          currentConfig.subnet = normalized;
          currentConfig.gatewayIp = `${normalized}1`;
          parser.setSubnet(normalized);
          devices.setSubnet(normalized, currentConfig.gatewayIp);
          devices.scan();
          io.emit("config_change", currentConfig);
        }
      }
    });

    socket.on("start_recording", (data) => {
      if (activeRecording) {
        stopActiveRecording();
      }
      const format = data?.format === "csv" ? "csv" : "json";
      const timestamp = new Date().toISOString().replace(/[:.]/g, "-");
      const filename = `capture_${timestamp}.${format}`;
      const filepath = path.join(RECORDINGS_DIR, filename);

      try {
        const stream = fs.createWriteStream(filepath, { flags: "a" });
        if (format === "csv") {
          stream.write("timestamp,length,srcIp,srcPort,dstIp,dstPort,protocol,app,domain,direction,clientIp,info\n");
        } else {
          stream.write("[\n");
        }

        activeRecording = {
          stream,
          filepath,
          filename,
          format,
          count: 0,
          startTime: Date.now()
        };

        io.emit("recording_status", getRecordingSnapshot());
        console.log(`[Recording] Started: ${filename}`);
      } catch (err) {
        socket.emit("error", { message: `Failed to start recording: ${err.message}` });
      }
    });

    socket.on("stop_recording", () => {
      stopActiveRecording();
    });

    socket.on("clear_stats", () => {
      stats.totalPackets = 0;
      stats.uploadBytes = 0;
      stats.downloadBytes = 0;
      Object.keys(stats.protocols).forEach(k => stats.protocols[k] = 0);
      appRegistry.clear();
      devices.resetStats();
      io.emit("stats", stats);
      io.emit("app_stats", []);
      io.emit("devices", devices.getAll());
    });

    socket.on("disconnect", () => {
      console.log(`[Socket] Client disconnected: ${socket.id}`);
    });
  });

  // Smooth packet batch delivery every 80ms
  setInterval(() => {
    if (packetBatch.length > 0 && ioInstance) {
      ioInstance.emit("packets", packetBatch);
      packetBatch = [];
    }
  }, 80);

  // Rate calculation, device updates, app-group stats, and recording count broadcast every 1s
  setInterval(() => {
    stats.packetsPerSec = ratePktCount;
    stats.bytesPerSec = rateByteCount;
    ratePktCount = 0;
    rateByteCount = 0;

    devices.tickRates();

    if (ioInstance) {
      ioInstance.emit("stats", stats);
      ioInstance.emit("devices", devices.getAll());
      ioInstance.emit("app_stats", getSortedAppStats());
      if (activeRecording) {
        ioInstance.emit("recording_status", getRecordingSnapshot());
      }
    }
  }, 1000);
}

function handleIncomingPacket(raw, isRawString = true) {
  const pkt = isRawString ? parser.parsePacket(raw) : raw;
  if (!pkt) return;

  stats.totalPackets += 1;
  ratePktCount += 1;
  rateByteCount += pkt.length;

  if (pkt.direction === "upload") {
    stats.uploadBytes += pkt.length;
  } else {
    stats.downloadBytes += pkt.length;
  }

  const protoKey = stats.protocols[pkt.protocol] !== undefined ? pkt.protocol : "OTHER";
  stats.protocols[protoKey] += 1;

  // Track per-device stats (including specific app breakdown)
  if (pkt.clientIp) {
    devices.recordTraffic(pkt.clientIp, pkt.length, pkt.direction, pkt.app);
  }

  // Track global app stats (Instagram, YouTube, etc.)
  if (pkt.app && pkt.app.name) {
    trackAppTraffic(pkt.app, pkt.length, pkt.direction, pkt.clientIp);
  }

  // Record to file if active
  if (activeRecording) {
    writeToRecording(pkt);
  }

  // Queue into batch
  packetBatch.push(pkt);
  if (packetBatch.length > 100) {
    packetBatch.shift();
  }
}

function trackAppTraffic(app, length, direction, clientIp) {
  let entry = appRegistry.get(app.name);
  if (!entry) {
    entry = {
      name: app.name,
      category: app.category,
      icon: app.icon,
      color: app.color,
      uploadBytes: 0,
      downloadBytes: 0,
      totalBytes: 0,
      packetCount: 0,
      clients: new Set(),
      lastSeen: Date.now()
    };
    appRegistry.set(app.name, entry);
  }

  entry.lastSeen = Date.now();
  entry.totalBytes += length;
  entry.packetCount += 1;
  if (direction === "upload") {
    entry.uploadBytes += length;
  } else {
    entry.downloadBytes += length;
  }
  if (clientIp) {
    entry.clients.add(clientIp);
  }
}

function getSortedAppStats() {
  return Array.from(appRegistry.values())
    .map(app => ({
      ...app,
      clientCount: app.clients.size,
      clients: Array.from(app.clients)
    }))
    .sort((a, b) => b.totalBytes - a.totalBytes); // sorted by usage volume descending
}

function writeToRecording(pkt) {
  if (!activeRecording) return;
  activeRecording.count += 1;

  if (activeRecording.format === "csv") {
    const safeDomain = (pkt.domain || "").replace(/,/g, ";").replace(/"/g, '""');
    const safeApp = (pkt.app?.name || "").replace(/,/g, ";").replace(/"/g, '""');
    const safeInfo = (pkt.info || "").replace(/,/g, ";").replace(/"/g, '""');
    const line = `${pkt.timestamp},${pkt.length},${pkt.srcIp},${pkt.srcPort || ""},${pkt.dstIp},${pkt.dstPort || ""},${pkt.protocol},"${safeApp}","${safeDomain}",${pkt.direction},${pkt.clientIp || ""},"${safeInfo}"\n`;
    activeRecording.stream.write(line);
  } else {
    const prefix = activeRecording.count === 1 ? "" : ",\n";
    activeRecording.stream.write(prefix + JSON.stringify(pkt));
  }
}

function startCapture(iface, subnet) {
  parser.setSubnet(subnet);
  devices.setSubnet(subnet, currentConfig.gatewayIp);

  tshark.start({
    iface,
    subnet,
    onPacket: (rawLine) => {
      handleIncomingPacket(rawLine, true);
    },
    onStatusChange: (status) => {
      if (ioInstance) {
        ioInstance.emit("status_change", status);
      }
    },
    onError: (errObj) => {
      if (ioInstance) {
        ioInstance.emit("capture_error", errObj);
      }
    },
    onDebugLog: (entry) => {
      if (ioInstance) {
        ioInstance.emit("debug_log", entry);
      }
    }
  });

  if (ioInstance) {
    ioInstance.emit("status_change", tshark.getStatus());
    ioInstance.emit("debug_info", tshark.getDebugInfo());
  }
}

module.exports = {
  setupSockets,
  startCapture,
  stopActiveRecording,
  getConfig: () => currentConfig,
  getStats: () => stats
};
