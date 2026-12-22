# NetVision V3 — Pure Native Portable Desktop App (Rust + egui)

[![Cargo Test](https://github.com/sangrechy/project_netvision/actions/workflows/cargo-test.yml/badge.svg)](https://github.com/sangrechy/project_netvision/actions/workflows/cargo-test.yml)
[![Build NetVision V3](https://github.com/sangrechy/project_netvision/actions/workflows/build-v3.yml/badge.svg)](https://github.com/sangrechy/project_netvision/actions/workflows/build-v3.yml)

A 100% standalone, zero-web, zero-Node.js, zero-`tshark`, zero-Npcap native desktop application for **Linux** and **Windows**, compiled into a single portable executable.

---

## ✨ Why V3?

- **Single Portable Executable (~6–10 MB):** No Node.js, no browser, no WebView, no `tshark`, and no Npcap.
- **Pure-Rust Native Capture Engine:**
  - **Linux:** Kernel `AF_PACKET` raw sockets (`sudo ./netvision` or one-time `sudo setcap cap_net_raw,cap_net_admin+eip ./netvision`).
  - **Windows:** Native Winsock2 `SIO_RCVALL` raw IP sockets (Right-click `netvision.exe` → **Run as Administrator**).
- **Zero-Dependency Protocol Parsers:** Built-in pure-Rust parsers for Ethernet, IPv4, IPv6, TCP, UDP, ICMP, DNS (with 5-min IP→domain cache), TLS ClientHello SNI, QUIC, HTTP Host, and DHCP Option 12 hostnames.
- **V1 Cyber-Terminal Native UI (`egui` / `eframe`):** Ultra-clean, zero-clutter dark monospace terminal layout — Topbar (radar reticle, interface picker, START/STOP, JSON/CSV REC, DBG console, 24h clock), left Device Sidebar (`All Traffic` + per-device cards with `↑/↓` traffic bars), full-height Live Rolling Traffic Table (`TIME`, `DOMAIN`, color-coded `PROTO` badges, `SRC IP`, `DST IP`, `TRANSFER`, `PAYLOAD PREVIEW`), Packet Inspector modal, and protocol counter Footer Bar.

---

## 🚀 Running

### Linux
```bash
# Option 1: Run with sudo
sudo ./netvision

# Option 2: Grant raw capture once, then run without sudo
sudo setcap cap_net_raw,cap_net_admin+eip ./netvision
./netvision
```

### Windows
Right-click `netvision.exe` → **Run as Administrator**.

---

## 🛠️ Building From Source

```bash
cd v3
cargo test
cargo build --release
# Output binary:
#   Linux:   v3/target/release/netvision
#   Windows: v3\target\release\netvision.exe
```

Or trigger the **Build NetVision V3** GitHub Actions workflow to download pre-built Linux & Windows portable binaries automatically.
