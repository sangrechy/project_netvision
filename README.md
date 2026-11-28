# NetVision — Passive Hotspot Traffic Intelligence Dashboard

A real-time network monitoring dashboard for devices connected to your hotspot.
Passively captures, parses, and visualises network traffic — no MITM, no decryption, and no packet injection.

---

## Core Capabilities

| Feature | Detail |
|---------|--------|
| **Device Discovery & Tracking** | Detects connected hotspot clients with IP, MAC, OUI vendor lookup, online status, and upload/download activity |
| **Domain Resolution** | Resolves destinations via an SNI → DNS cache → HTTP Host → IP fallback priority chain |
| **Live Traffic Stream** | Real-time rolling packet view with automatic pruning of old entries |
| **Protocol Classification** | Identifies and breaks down traffic across DNS, TLS, QUIC, HTTP, HTTP2, TCP, UDP, DHCP, ICMP, and more |
| **Direction Awareness** | Distinguishes upload (↑) and download (↓) traffic based on hotspot subnet ownership |
| **Live Telemetry** | Real-time protocol counters and bandwidth statistics |
| **Session Recording** | Exports captured traffic logs to timestamped JSON or CSV files |
| **Interface Switching** | Switch the monitored capture interface directly from the UI |
| **Mock / Demo Mode** | Simulated traffic mode for testing the dashboard without live packet capture |

---

## What This Does NOT Do

- ✗ WiFi cracking or deauthentication
- ✗ Decrypt HTTPS / SSL stripping
- ✗ MITM attacks or ARP spoofing
- ✗ Packet injection or traffic modification
- ✗ Monitor-mode sniffing of nearby networks
- ✓ Passively reads metadata from packets flowing through your own hotspot gateway

---

## Getting Started

Installation, configuration, and architecture details are documented inside each version's own `README.md`.
