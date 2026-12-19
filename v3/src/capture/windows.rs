#![cfg(target_os = "windows")]

use crate::dns_cache::DnsCache;
use crate::models::{CaptureMode, NetworkConfig, NetworkInterface, NetworkMode};
use crate::parser::parse_ip_packet;
use crate::state::AppState;
use std::collections::HashSet;
use std::net::Ipv4Addr;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows_sys::Win32::Networking::WinSock::{
    bind, closesocket, recv, setsockopt, socket, WSACleanup, WSAGetLastError, WSAIoctl, WSAStartup,
    AF_INET, INVALID_SOCKET, IPPROTO_IP, RCVALL_ON, SIO_RCVALL, SOCKADDR, SOCKADDR_IN, SOCKET_ERROR,
    SOCK_RAW, SOL_SOCKET, SO_RCVTIMEO, WSADATA,
};

pub fn get_subnet_from_ip(ip: &str) -> String {
    let parts: Vec<&str> = ip.split('.').collect();
    if parts.len() == 4 {
        format!("{}.{}.{}.", parts[0], parts[1], parts[2])
    } else {
        "192.168.137.".to_string()
    }
}

pub fn get_default_gateways() -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let ps = "Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.NextHop)|$($_.InterfaceAlias)\" }";
    if let Ok(cmd) = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps])
        .output()
    {
        for line in String::from_utf8_lossy(&cmd.stdout).lines() {
            let trimmed = line.trim();
            if let Some((hop, alias)) = trimmed.split_once('|') {
                if !hop.is_empty() && hop != "0.0.0.0" {
                    out.push((hop.to_string(), Some(alias.to_string())));
                }
            }
        }
    }
    out
}

pub fn list_interfaces() -> (Vec<NetworkInterface>, HashSet<String>) {
    let mut ifaces = Vec::new();
    let mut local_ips = HashSet::new();

    let ps = "Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -ne '127.0.0.1' -and $_.IPAddress -notlike '169.254.*' } | ForEach-Object { $a = Get-NetAdapter -InterfaceIndex $_.InterfaceIndex -ErrorAction SilentlyContinue; \"$($_.InterfaceAlias)|$($_.IPAddress)|$($a.MacAddress)\" }";
    if let Ok(cmd) = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps])
        .output()
    {
        for line in String::from_utf8_lossy(&cmd.stdout).lines() {
            let parts: Vec<&str> = line.trim().split('|').collect();
            if parts.len() >= 2 && !parts[0].is_empty() && !parts[1].is_empty() {
                let name = parts[0].to_string();
                let ip = parts[1].to_string();
                let mac = parts
                    .get(2)
                    .map(|m| m.replace('-', ":").to_ascii_lowercase())
                    .filter(|m| m.len() == 17);
                let lower = name.to_ascii_lowercase();
                let is_virtual = lower.contains("vethernet")
                    || lower.contains("wsl")
                    || lower.contains("vmware")
                    || lower.contains("virtualbox");
                let is_hotspot = ip.starts_with("192.168.137.") || lower.starts_with("local area connection*");

                local_ips.insert(ip.to_ascii_lowercase());
                ifaces.push(NetworkInterface {
                    name,
                    address: ip,
                    mac,
                    is_virtual,
                    is_hotspot_candidate: is_hotspot,
                });
            }
        }
    }

    (ifaces, local_ips)
}

pub fn auto_detect_network() -> (NetworkConfig, Vec<NetworkInterface>, HashSet<String>) {
    let (ifaces, local_ips) = list_interfaces();
    let gateways = get_default_gateways();
    let router_ips: Vec<String> = gateways.iter().map(|(ip, _)| ip.clone()).collect();

    if let Some(hs) = ifaces.iter().find(|i| i.is_hotspot_candidate) {
        let cfg = NetworkConfig {
            platform: "windows".to_string(),
            network_mode: NetworkMode::Hotspot,
            is_hotspot_active: true,
            iface: hs.name.clone(),
            subnet: get_subnet_from_ip(&hs.address),
            local_ip: hs.address.clone(),
            local_mac: hs.mac.clone(),
            gateway_ip: hs.address.clone(),
            router_ips,
        };
        return (cfg, ifaces, local_ips);
    }

    let primary_alias = gateways.first().and_then(|(_, a)| a.clone());
    let active = primary_alias
        .as_deref()
        .and_then(|a| ifaces.iter().find(|i| i.name.eq_ignore_ascii_case(a)))
        .or_else(|| ifaces.iter().find(|i| !i.is_virtual))
        .or_else(|| ifaces.first());

    if let Some(a) = active {
        let gw = gateways
            .iter()
            .find(|(_, al)| al.as_deref().map(|x| x.eq_ignore_ascii_case(&a.name)).unwrap_or(false))
            .map(|(ip, _)| ip.clone())
            .unwrap_or_else(|| a.address.clone());

        let cfg = NetworkConfig {
            platform: "windows".to_string(),
            network_mode: NetworkMode::Local,
            is_hotspot_active: false,
            iface: a.name.clone(),
            subnet: get_subnet_from_ip(&a.address),
            local_ip: a.address.clone(),
            local_mac: a.mac.clone(),
            gateway_ip: gw,
            router_ips,
        };
        return (cfg, ifaces, local_ips);
    }

    (NetworkConfig::default(), ifaces, local_ips)
}

pub fn scan_neighbors(state: &AppState) {
    let (mode, subnet, gateway_ip, local_ip, router_ips) = {
        let s = state.lock().unwrap();
        (
            s.config.network_mode.clone(),
            s.config.subnet.clone(),
            s.config.gateway_ip.clone(),
            s.config.local_ip.clone(),
            s.config.router_ips.clone(),
        )
    };

    if mode == NetworkMode::Local {
        if let Ok(mut s) = state.lock() {
            s.ensure_self_device();
        }
        return;
    }

    if let Ok(cmd) = Command::new("arp").arg("-a").output() {
        let text = String::from_utf8_lossy(&cmd.stdout);
        let mut s = state.lock().unwrap();
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let ip = parts[0];
                let mac = parts[1].replace('-', ":").to_ascii_lowercase();
                if mac.len() != 17 || !ip.starts_with(&subnet) {
                    continue;
                }
                if ip == gateway_ip || ip == local_ip || router_ips.iter().any(|r| r == ip) {
                    continue;
                }
                if let Some(last) = ip.rsplit('.').next() {
                    if last == "0" || last == "255" {
                        continue;
                    }
                }
                s.upsert_neighbor(ip.to_string(), mac, None);
            }
        }
    }
}

/// Captures raw IPv4 packets directly via Windows Winsock2 SIO_RCVALL (Admin only — ZERO Npcap, ZERO tshark!)
pub fn run_capture_loop(iface: String, stop_flag: Arc<AtomicBool>, state: AppState) {
    let bind_ip_str = {
        let s = state.lock().unwrap();
        s.interfaces
            .iter()
            .find(|i| i.name.eq_ignore_ascii_case(&iface))
            .map(|i| i.address.clone())
            .unwrap_or_else(|| s.config.local_ip.clone())
    };

    let bind_ip: Ipv4Addr = match bind_ip_str.parse() {
        Ok(ip) => ip,
        Err(_) => {
            state.lock().unwrap().set_error(
                format!("No valid IPv4 address for adapter '{}'", iface),
                "Pick an active IPv4 adapter from the IF dropdown.",
                None,
            );
            return;
        }
    };

    unsafe {
        let mut wsa: WSADATA = std::mem::zeroed();
        if WSAStartup(0x0202, &mut wsa) != 0 {
            state.lock().unwrap().set_error(
                "WSAStartup failed",
                "Restart NetVision as Administrator.",
                None,
            );
            return;
        }

        let sock = socket(AF_INET as i32, SOCK_RAW, IPPROTO_IP);
        if sock == INVALID_SOCKET {
            let err = WSAGetLastError();
            WSACleanup();
            state.lock().unwrap().set_error(
                format!("Raw socket creation failed (WSA error {})", err),
                "Right-click netvision.exe and choose 'Run as Administrator' (required for Windows SIO_RCVALL raw capture).",
                None,
            );
            return;
        }

        let mut addr: SOCKADDR_IN = std::mem::zeroed();
        addr.sin_family = AF_INET;
        addr.sin_port = 0;
        addr.sin_addr.S_un.S_addr = u32::from_ne_bytes(bind_ip.octets());

        if bind(sock, &addr as *const SOCKADDR_IN as *const SOCKADDR, std::mem::size_of::<SOCKADDR_IN>() as i32) == SOCKET_ERROR {
            let err = WSAGetLastError();
            closesocket(sock);
            WSACleanup();
            state.lock().unwrap().set_error(
                format!("Failed to bind raw socket to {} (WSA error {})", bind_ip, err),
                "Ensure the adapter is active and run as Administrator.",
                None,
            );
            return;
        }

        let mut opt_val: u32 = RCVALL_ON as u32;
        let mut bytes_ret: u32 = 0;
        if WSAIoctl(
            sock,
            SIO_RCVALL,
            &mut opt_val as *mut u32 as *mut core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
            std::ptr::null_mut(),
            0,
            &mut bytes_ret,
            std::ptr::null_mut(),
            None,
        ) == SOCKET_ERROR
        {
            let err = WSAGetLastError();
            closesocket(sock);
            WSACleanup();
            state.lock().unwrap().set_error(
                format!("WSAIoctl(SIO_RCVALL) failed (WSA error {})", err),
                "Right-click netvision.exe -> Run as Administrator. Also verify Windows Firewall allows NetVision.",
                None,
            );
            return;
        }

        // 250ms receive timeout for instant stop/switch
        let timeout_ms: u32 = 250;
        setsockopt(
            sock,
            SOL_SOCKET,
            SO_RCVTIMEO,
            &timeout_ms as *const u32 as *const u8,
            std::mem::size_of::<u32>() as i32,
        );

        {
            let mut s = state.lock().unwrap();
            s.status.mode = CaptureMode::Live;
            s.status.iface = iface.clone();
            s.status.last_error = None;
            s.push_log(
                "INFO",
                format!("Native Windows SIO_RCVALL capture active on '{}' ({})", iface, bind_ip),
                None,
            );
        }

        let mut buf = vec![0u8; 65536];
        let mut dns_cache = DnsCache::new();
        let mut pkt_id: u64 = 1;
        let mut consecutive_errors: u32 = 0;

        let (mut cfg, mut local_ips) = {
            let s = state.lock().unwrap();
            (s.config.clone(), s.local_ips.clone())
        };
        let mut last_refresh = std::time::Instant::now();

        while !stop_flag.load(Ordering::Relaxed) {
            let n = recv(sock, buf.as_mut_ptr(), buf.len() as i32, 0);
            if n < 0 {
                let err = WSAGetLastError();
                // 10060 = WSAETIMEDOUT (expected from our 250ms timeout), 10004 = interrupted
                if err == 10060 || err == 10004 {
                    consecutive_errors = 0;
                } else {
                    consecutive_errors += 1;
                    if consecutive_errors >= 20 {
                        closesocket(sock);
                        WSACleanup();
                        state.lock().unwrap().set_error(
                            format!("Capture on '{}' failed (WSA error {})", iface, err),
                            "The adapter may have gone down. Select it again or press RETRY.",
                            None,
                        );
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                continue;
            }
            consecutive_errors = 0;
            if n == 0 {
                continue;
            }
            if last_refresh.elapsed() >= std::time::Duration::from_secs(1) {
                let s = state.lock().unwrap();
                cfg = s.config.clone();
                local_ips = s.local_ips.clone();
                last_refresh = std::time::Instant::now();
            }
            let ip_bytes = &buf[..n as usize];
            if let Some(parsed) = parse_ip_packet(ip_bytes, n as usize, pkt_id, &cfg, &local_ips, &mut dns_cache) {
                pkt_id += 1;
                let mut s = state.lock().unwrap();
                if let Some((ip, host)) = parsed.discovered_host {
                    s.update_hostname(&ip, &host);
                }
                s.ingest_packet(parsed.event);
            }
        }

        closesocket(sock);
        WSACleanup();
    }

    let mut s = state.lock().unwrap();
    if s.status.mode == CaptureMode::Live {
        s.status.mode = CaptureMode::Paused;
    }
    s.push_log("INFO", format!("Capture stopped on '{}'", iface), None);
}
