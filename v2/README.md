# NetVision V2 — Neumorphic Hotspot Traffic Intelligence

A high-fidelity, real-time network intelligence dashboard designed for monitoring devices connected to your mobile hotspot (Windows or Linux).
Features a state-of-the-art **Neumorphic / Soft UI** design with seamless **Dark and Light Mode**, tactile controls, and a unified cross-platform backend.

Passively captures, parses, and visualizes network packets — no MITM, no decryption, no packet injection.

---

## ✨ What's New in V2

1. **Neumorphic / Soft UI Aesthetics**:
   - Calibrated convex elevations (`shadow-neu-flat`) and debossed wells (`shadow-neu-inset`).
   - **Tactile Floating Gateway Card**: Displays Gateway IPv4, interface, client count, and iridescent holographic accents.
   - **Concentric Radial Statistics Dial**: Interactive segmented donut gauge visualizing real-time protocol breakdown with an extruded central velocity indicator.
   - **Tactile Rocker Switches**: Physical-style toggle switch for live packet capture pause/resume.
   - **Recessed Progress Sliders**: Smooth progress tracks for bandwidth utilization and device throughput.

2. **First-Class Dark & Light Mode**:
   - Deep slate obsidian neumorphism in Dark Mode.
   - Crisp, soft-pearl neumorphism in Light Mode.
   - One-click tactile sun/moon toggle switch with automatic local storage persistence.

3. **Unified Cross-Platform Core (Windows & Linux)**:
   - Single backend codebase that auto-detects operating system:
     - **Windows**: Supports Windows Mobile Hotspot (`192.168.137.x`), PowerShell `Get-NetNeighbor`, Netsh, and reverse DNS PTR resolution.
     - **Linux**: Supports NetworkManager Hotspot (`10.42.0.x`), `/proc/net/arp`, and dnsmasq DHCP leases.
   - Dynamic interface switching from the UI without restarting the server.

4. **Live Tshark Capture Engine & Debug Diagnostics**:
   - Auto-locates `tshark` on Windows (`C:\Program Files\Wireshark\tshark.exe` / `PATH`) and Linux (`/usr/bin/tshark`).
   - Built-in **Capture Diagnostics & Debug Console** (`/api/debug` + UI modal) showing live `tshark` stderr, process PID, parser stats, actionable fix hints, and one-click Retry Capture.

---

## ⚡ Quick Start

### Windows (1-Click)
Simply double-click or run:
```cmd
windows_start.bat
```
*(or run `powershell -ExecutionPolicy Bypass -File windows_start.ps1`)*

### Linux (1-Click)
```bash
chmod +x linux_start.sh
./linux_start.sh
```

Open your browser at: **`http://localhost:5173`**

---

## 🛠 Manual Execution

### Backend
```bash
cd v2/backend
npm install
npm start
```

### Frontend
```bash
cd v2/frontend
npm install
npm run dev
```

---

## 📁 V2 Architecture & File Map

```text
v2/
├── backend/
│   ├── server.js              # Common Express + Socket.IO server entrypoint
│   ├── os-adapter.js          # Platform dispatcher (loads ./windows or ./linux)
│   ├── devices.js             # Common device registry, OUI lookup & traffic tracker
│   ├── tshark.js              # Common live tshark manager & error/debug handler
│   ├── parser.js              # Common packet parser, protocol classifier, SNI/DNS
│   ├── app-classifier.js      # Common high-level app & service classifier
│   ├── dns-cache.js           # Common in-memory IP → domain cache (5-min TTL)
│   ├── oui.js                 # Common MAC OUI vendor database (~300 vendors)
│   ├── sockets.js             # Common WebSocket hub, stats aggregator & recorder
│   ├── windows/               # Windows-specific platform driver
│   │   ├── index.js
│   │   ├── network.js         # Windows Mobile Hotspot & Get-NetRoute gateways
│   │   ├── devices.js         # PowerShell Get-NetNeighbor, arp -a, nbtstat, PTR
│   │   └── tshark.js          # tshark.exe discovery & Npcap/Admin hints
│   ├── linux/                 # Linux-specific platform driver
│   │   ├── index.js
│   │   ├── network.js         # Linux NM/AP hotspot & ip route gateways
│   │   ├── devices.js         # /proc/net/arp, ip neigh, dnsmasq leases, getent
│   │   └── tshark.js          # tshark discovery & setcap/sudo hints
│   ├── recordings/            # Directory for exported JSON / CSV captures
│   └── package.json
│
├── frontend/
│   ├── src/
│   │   ├── main.jsx           # React root
│   │   ├── App.jsx            # Main dashboard shell & rolling 5s packet buffer
│   │   ├── socket.js          # Socket.IO client singleton
│   │   ├── index.css          # Neumorphic lighting variables & custom styles
│   │   └── components/
│   │       ├── Header.jsx           # Tactile topbar with rocker switch & theme toggle
│   │       ├── GatewayCard.jsx      # Tactile holographic card (Gateway / Local Node)
│   │       ├── RadialStatsDial.jsx  # Concentric extruded dial with protocol breakdown
│   │       ├── MetricsPanel.jsx     # Protocol counters & throughput stats
│   │       ├── DeviceList.jsx       # Connected devices with vendor tags & activity bars
│   │       ├── AppGroups.jsx        # Grouped applications ranked by bandwidth usage
│   │       ├── TrafficTable.jsx     # Live rolling packet stream with packet inspector
│   │       ├── RecordModal.jsx      # Dialog to export & manage JSON/CSV captures
│   │       └── DebugModal.jsx       # Live capture diagnostics, stderr & debug log console
│   ├── index.html
│   ├── vite.config.js
│   ├── tailwind.config.js     # Neumorphic dual-shadows and color tokens
│   ├── postcss.config.js
│   └── package.json
│
├── windows_start.bat          # Windows 1-click launcher
├── windows_start.ps1          # Windows PowerShell launcher
├── linux_start.sh             # Linux 1-click launcher
└── README.md
```

---

## 🔒 Security & Privacy Notice
- NetVision V2 does **NOT** perform ARP spoofing, MITM, or SSL decryption.
- Passively monitors metadata (DNS queries, TLS SNI headers, QUIC handshakes, IP headers) routed through your own computer's hotspot adapter.
