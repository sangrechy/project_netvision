# 📡 NetVision — Passive Hotspot Traffic Intelligence Dashboard

[![Cargo Test](https://github.com/sangrechy/project_netvision/actions/workflows/cargo-test.yml/badge.svg)](https://github.com/sangrechy/project_netvision/actions/workflows/cargo-test.yml)
[![Build NetVision V3](https://github.com/sangrechy/project_netvision/actions/workflows/build-v3.yml/badge.svg)](https://github.com/sangrechy/project_netvision/actions/workflows/build-v3.yml)

A real-time, cross-platform network monitoring dashboard built with **Node.js, Express, Socket.IO, React, Tailwind CSS, and `tshark`** — tracking devices connected to your hotspot (or monitoring your local adapter when no hotspot is active), classifying applications and protocols, measuring live bandwidth, and exporting traffic captures through purely passive packet inspection.

---

## 📸 Screenshots

| Light Mode Overview | Dark Mode Overview |
| :---: | :---: |
| ![Light Mode Overview](docs/screenshots/v2-dashboard-light.png) | ![Dark Mode Overview](docs/screenshots/v2-dashboard-dark.png) |
| *Neumorphic Soft UI with Gateway/Local Node card, Concentric Radial Dial & live protocol breakdown* | *Deep slate obsidian dark mode with real-time packet velocity & throughput telemetry* |

| Users, Devices & Grouped Apps | Live Rolling Packet Stream | Capture Diagnostics & Debug Console |
| :---: | :---: | :---: |
| ![Users & Grouped Apps](docs/screenshots/v2-apps-devices.png) | ![Live Traffic Stream](docs/screenshots/v2-live-traffic.png) | ![Debug Console](docs/screenshots/v2-debug-console.png) |
| *Automatic `This Device` vs hotspot client detection, OUI vendor lookup & apps ranked by usage* | *Filterable 5-second rolling stream by protocol, direction, device, or app with Packet Inspector* | *Live `tshark` process telemetry, parser counters, stderr diagnostics & one-click retry* |

*(IP addresses, subnets, and MAC addresses are blurred in screenshots for privacy.)*

---

## ✨ Features

- **Real-Time Passive Packet Inspection (`tshark`)**:
  - Streams live packets via `tshark -T ek` with zero MITM, no decryption, and no packet injection.
  - Classifies protocols across **TLS, QUIC, DNS, HTTP, HTTP2, TCP, UDP, DHCP, and ICMP**.
  - Resolves destinations through an **SNI → DNS cache → HTTP Host → IP fallback** priority chain.
- **Accurate Device & Hotspot Identification**:
  - **Hotspot Mode**: Auto-detects active Windows Mobile Hotspot (`192.168.137.x`) and Linux NetworkManager/AP hotspots (`10.42.x.x`), excluding local gateway & upstream router IPs so only real connected clients appear.
  - **Local Device Mode**: When no hotspot is active, monitors your active adapter and clearly labels your machine as **`This Device`** instead of misclassifying local/router IPs as unknown clients.
  - Multi-tier hostname discovery (DHCP Option 12, mDNS `.local`, NetBIOS / `getent`, reverse DNS PTR) paired with a ~300-vendor MAC OUI database.
- **Application Grouping & Live Filtering**:
  - Groups fragmented CDN domains into recognizable services (YouTube, Instagram, GitHub, Cloudflare, Google, Discord, Spotify, WhatsApp, etc.) ranked by bandwidth usage.
  - Click any device or app card to filter the live traffic table instantly.
- **Session Recording & Diagnostics**:
  - Export live traffic captures to timestamped **JSON** or **CSV** files directly from the UI, with built-in download and delete controls.
  - Built-in **Capture Diagnostics & Debug Console** (`/api/debug` + UI modal) showing live `tshark` PID, parsed packet counts, stderr output, platform-specific fix hints, and one-click Retry Capture.
- **Decoupled Cross-Platform Backend (Windows & Linux)**:
  - Common core (`server.js`, `sockets.js`, `parser.js`, `devices.js`, `tshark.js`) cleanly decoupled from OS-specific platform drivers under `v2/backend/windows/` and `v2/backend/linux/`.

---

## 🚀 Quick Start (V2)

### Prerequisites
- **Node.js 18+**
- **Wireshark / `tshark`** installed and accessible in `PATH`:
  - **Linux (Fedora / RHEL):** `sudo dnf install wireshark-cli`
  - **Linux (Ubuntu / Debian):** `sudo apt install tshark`
  - **Windows:** Install [Wireshark](https://www.wireshark.org/) with **Npcap**

### 1-Click Launchers
- **Windows:** Double-click [`v2/windows_start.bat`](v2/windows_start.bat) *(or run `powershell -ExecutionPolicy Bypass -File v2/windows_start.ps1`)*
- **Linux:**
  ```bash
  chmod +x v2/linux_start.sh
  ./v2/linux_start.sh
  ```

### Manual Run
```bash
# Terminal 1 — Backend (http://localhost:3001)
cd v2/backend
npm install
npm start

# Terminal 2 — Frontend (http://localhost:5173)
cd v2/frontend
npm install
npm run dev
```

---

## 🗂️ Repository Versions

| Version | Description | Documentation |
|---------|-------------|---------------|
| **[`v3/`](v3/)** | **Portable Native (Rust + `egui`)** — Single standalone executable for Linux & Windows, zero web/Node/`tshark`/Npcap, native `AF_PACKET` & `SIO_RCVALL` raw socket capture | [`v3/README.md`](v3/README.md) |
| **[`v2/`](v2/)** | **Web Dashboard** — Neumorphic Dark/Light UI, decoupled Windows & Linux drivers, app grouping, `This Device` / Hotspot mode, and Capture Debug Console | [`v2/README.md`](v2/README.md) |
| **[`v1/`](v1/)** | Legacy — Cyber-terminal / CRT aesthetic dashboard (separate Linux & Windows scripts) | [`v1/README.md`](v1/README.md) |

---

## 🔒 Privacy & Security

Designed strictly for passive monitoring of metadata from traffic flowing through your own hotspot gateway or local adapter.
- ✗ No Wi-Fi cracking or deauthentication
- ✗ No MITM attacks or ARP spoofing
- ✗ No HTTPS decryption or SSL stripping
- ✗ No packet injection or traffic modification
