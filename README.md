# 📡 NetVision — Passive Hotspot Traffic Intelligence Dashboard

A real-time network monitoring dashboard that tracks devices connected to your hotspot and analyzes their network traffic. Discovers connected devices, identifies domains and protocols, monitors upload/download activity, and displays live network statistics — all through passive packet inspection.

## 🔍 Key Features

- 📱 Device discovery and tracking with IP, MAC, and OUI vendor details.
- 🌐 Domain identification using SNI, DNS cache, and HTTP Host metadata (with IP fallback).
- 📊 Live rolling traffic stream and real-time bandwidth statistics.
- 🔄 Upload/download direction tracking based on hotspot subnet ownership.
- 🧩 Protocol classification (DNS, TLS, QUIC, HTTP, HTTP2, TCP, UDP, DHCP, ICMP, and more).
- 💾 Export captured traffic logs in JSON and CSV formats.
- 🔌 Switch monitored network interfaces directly from the dashboard.
- 🧪 Built-in mock mode for testing without live packet capture.

## 🔒 Privacy & Security

Designed for passive monitoring of metadata from traffic flowing through your own hotspot gateway. No Wi-Fi cracking, deauthentication, MITM, ARP spoofing, HTTPS decryption, or packet injection.

---

> Installation, setup, and version-specific details are available in each version's own `README.md`.
