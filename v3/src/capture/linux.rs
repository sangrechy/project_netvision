#![cfg(target_os = "linux")]

use crate::dns_cache::DnsCache;
use crate::models::{CaptureMode, NetworkConfig, NetworkInterface, NetworkMode};
use crate::parser::parse_ethernet_frame;
use crate::state::AppState;
use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString};
use std::fs;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn get_subnet_from_ip(ip: &str) -> String {
    let parts: Vec<&str> = ip.split('.').collect();
    if parts.len() == 4 {
        format!("{}.{}.{}.", parts[0], parts[1], parts[2])
    } else {
        "10.42.0.".to_string()
    }
}

pub fn get_default_gateways() -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    if let Ok(cmd) = Command::new("ip").args(["-4", "route", "show", "default"]).output() {
        let text = String::from_utf8_lossy(&cmd.stdout);
        for line in text.lines() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            let mut via = None;
            let mut dev = None;
            for i in 0..tokens.len() {
                if tokens[i] == "via" && i + 1 < tokens.len() {
                    via = Some(tokens[i + 1].to_string());
                } else if tokens[i] == "dev" && i + 1 < tokens.len() {
                    dev = Some(tokens[i + 1].to_string());
                }
            }
            if let Some(gw) = via {
                out.push((gw, dev));
            }
        }
    }
    out
}

fn is_ap_mode(iface: &str) -> bool {
    if let Ok(cmd) = Command::new("iw").args(["dev", iface, "info"]).output() {
        let text = String::from_utf8_lossy(&cmd.stdout);
        return text.lines().any(|l| l.trim().eq_ignore_ascii_case("type AP"));
    }
    false
}

fn read_mac_sysfs(iface: &str) -> Option<String> {
    let path = format!("/sys/class/net/{}/address", iface);
    fs::read_to_string(path).ok().map(|s| s.trim().to_ascii_lowercase()).filter(|s| s.len() == 17 && s != "00:00:00:00:00:00")
}

/// Enumerates all active non-loopback IPv4 interfaces AND collects all local IPv4/IPv6 addresses
pub fn list_interfaces() -> (Vec<NetworkInterface>, HashSet<String>) {
    let mut ifaces = Vec::new();
    let mut local_ips = HashSet::new();

    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) == 0 && !ifap.is_null() {
            let mut cur = ifap;
            while !cur.is_null() {
                let ifa = &*cur;
                if !ifa.ifa_name.is_null() && !ifa.ifa_addr.is_null() {
                    let name = CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
                    let is_loopback = (ifa.ifa_flags as i32 & libc::IFF_LOOPBACK) != 0;
                    let family = (*ifa.ifa_addr).sa_family as i32;

                    if !is_loopback && family == libc::AF_INET {
                        let sin = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                        let ip = Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr)).to_string();
                        local_ips.insert(ip.to_ascii_lowercase());

                        let is_virtual = name.starts_with("docker")
                            || name.starts_with("br-")
                            || name.starts_with("veth")
                            || name.starts_with("virbr")
                            || name.starts_with("tun")
                            || name.starts_with("tap");
                        let is_hotspot = !is_virtual
                            && (ip.starts_with("10.42.") || name.starts_with("ap") || is_ap_mode(&name));

                        ifaces.push(NetworkInterface {
                            mac: read_mac_sysfs(&name),
                            name,
                            address: ip,
                            is_virtual,
                            is_hotspot_candidate: is_hotspot,
                        });
                    } else if !is_loopback && family == libc::AF_INET6 {
                        let sin6 = &*(ifa.ifa_addr as *const libc::sockaddr_in6);
                        let ip6 = Ipv6Addr::from(sin6.sin6_addr.s6_addr).to_string();
                        local_ips.insert(ip6.to_ascii_lowercase());
                    }
                }
                cur = ifa.ifa_next;
            }
            libc::freeifaddrs(ifap);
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
            platform: "linux".to_string(),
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

    let primary_dev = gateways.first().and_then(|(_, d)| d.clone());
    let active = primary_dev
        .as_deref()
        .and_then(|d| ifaces.iter().find(|i| i.name == d))
        .or_else(|| ifaces.iter().find(|i| !i.is_virtual))
        .or_else(|| ifaces.first());

    if let Some(a) = active {
        let gw = gateways
            .iter()
            .find(|(_, d)| d.as_deref() == Some(a.name.as_str()))
            .map(|(ip, _)| ip.clone())
            .unwrap_or_else(|| a.address.clone());

        let cfg = NetworkConfig {
            platform: "linux".to_string(),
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

    // Read dnsmasq DHCP leases for hostnames
    let mut hostnames: HashMap<String, String> = HashMap::new();
    let mut lease_paths = vec![
        "/var/lib/misc/dnsmasq.leases".to_string(),
        "/var/lib/dnsmasq/dnsmasq.leases".to_string(),
        "/tmp/dhcp.leases".to_string(),
    ];
    if let Ok(entries) = fs::read_dir("/var/lib/NetworkManager") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("dnsmasq-") && name.ends_with(".leases") {
                lease_paths.push(e.path().to_string_lossy().into_owned());
            }
        }
    }
    for lf in lease_paths {
        if Path::new(&lf).exists() {
            if let Ok(content) = fs::read_to_string(&lf) {
                for line in content.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 4 && parts[3] != "*" {
                        hostnames.insert(parts[2].to_string(), parts[3].to_string());
                    }
                }
            }
        }
    }

    // Read /proc/net/arp
    if let Ok(arp) = fs::read_to_string("/proc/net/arp") {
        let mut s = state.lock().unwrap();
        for line in arp.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let ip = parts[0];
                let flags = parts[2];
                let mac = parts[3].to_ascii_lowercase();
                if flags == "0x0" || mac == "00:00:00:00:00:00" || !ip.starts_with(&subnet) {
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
                let host = hostnames.get(ip).cloned();
                s.upsert_neighbor(ip.to_string(), mac, host);
            }
        }
    }
}

/// Captures raw Ethernet frames directly from the Linux kernel via AF_PACKET (zero tshark!)
pub fn run_capture_loop(iface: String, stop_flag: Arc<AtomicBool>, state: AppState) {
    let c_iface = match CString::new(iface.as_str()) {
        Ok(c) => c,
        Err(e) => {
            state.lock().unwrap().set_error(
                format!("Invalid interface name '{}'", iface),
                "Select a valid network interface from the header dropdown.",
                Some(e.to_string()),
            );
            return;
        }
    };

    let if_index = unsafe { libc::if_nametoindex(c_iface.as_ptr()) };
    if if_index == 0 {
        state.lock().unwrap().set_error(
            format!("Network interface '{}' not found", iface),
            "Pick an active interface from the IF selector in the header.",
            None,
        );
        return;
    }

    let eth_p_all = (libc::ETH_P_ALL as u16).to_be() as libc::c_int;
    let fd = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, eth_p_all) };
    if fd < 0 {
        let err = std::io::Error::last_os_error();
        let hint = if err.raw_os_error() == Some(libc::EPERM) || err.raw_os_error() == Some(libc::EACCES) {
            "Run with `sudo ./netvision` or grant raw capture once: `sudo setcap cap_net_raw,cap_net_admin+eip ./netvision`"
        } else {
            "Failed to open Linux AF_PACKET raw socket. Check system permissions."
        };
        state.lock().unwrap().set_error(
            format!("AF_PACKET raw socket failed: {}", err),
            hint,
            Some(format!("errno={:?}", err.raw_os_error())),
        );
        return;
    }

    // Bind socket to the selected interface
    let mut sll: libc::sockaddr_ll = unsafe { std::mem::zeroed() };
    sll.sll_family = libc::AF_PACKET as u16;
    sll.sll_protocol = (libc::ETH_P_ALL as u16).to_be();
    sll.sll_ifindex = if_index as libc::c_int;

    let bind_res = unsafe {
        libc::bind(
            fd,
            &sll as *const libc::sockaddr_ll as *const libc::sockaddr,
            std::mem::size_of::<libc::sockaddr_ll>() as libc::socklen_t,
        )
    };
    if bind_res < 0 {
        let err = std::io::Error::last_os_error();
        unsafe { libc::close(fd) };
        state.lock().unwrap().set_error(
            format!("Failed to bind AF_PACKET socket to '{}': {}", iface, err),
            "Verify the interface is UP and try again.",
            None,
        );
        return;
    }

    // Set 250ms receive timeout so stop/interface-switch is instantaneous
    let tv = libc::timeval {
        tv_sec: 0,
        tv_usec: 250_000,
    };
    unsafe {
        libc::setsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            &tv as *const libc::timeval as *const libc::c_void,
            std::mem::size_of::<libc::timeval>() as libc::socklen_t,
        );
    }

    {
        let mut s = state.lock().unwrap();
        s.status.mode = CaptureMode::Live;
        s.status.iface = iface.clone();
        s.status.last_error = None;
        s.push_log("INFO", format!("Native Linux AF_PACKET capture active on '{}'", iface), None);
    }

    let mut buf = vec![0u8; 65536];
    let mut dns_cache = DnsCache::new();
    let mut pkt_id: u64 = 1;
    let mut consecutive_errors: u32 = 0;

    // Snapshot of config/local IPs, refreshed once per second instead of per packet
    let (mut cfg, mut local_ips) = {
        let s = state.lock().unwrap();
        (s.config.clone(), s.local_ips.clone())
    };
    let mut last_refresh = std::time::Instant::now();

    while !stop_flag.load(Ordering::Relaxed) {
        let n = unsafe { libc::recv(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0) };
        if n < 0 {
            let err = std::io::Error::last_os_error();
            match err.raw_os_error() {
                Some(libc::EAGAIN) | Some(libc::EINTR) => {
                    consecutive_errors = 0;
                }
                _ => {
                    consecutive_errors += 1;
                    if consecutive_errors >= 20 {
                        unsafe { libc::close(fd) };
                        state.lock().unwrap().set_error(
                            format!("Capture on '{}' failed: {}", iface, err),
                            "The interface may have gone down. Select it again or press RETRY.",
                            Some(format!("errno={:?}", err.raw_os_error())),
                        );
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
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

        let frame = &buf[..n as usize];
        if let Some(parsed) = parse_ethernet_frame(frame, pkt_id, &cfg, &local_ips, &mut dns_cache) {
            pkt_id += 1;
            let mut s = state.lock().unwrap();
            if let Some((ip, host)) = parsed.discovered_host {
                s.update_hostname(&ip, &host);
            }
            s.ingest_packet(parsed.event);
        }
    }

    unsafe { libc::close(fd) };
    let mut s = state.lock().unwrap();
    if s.status.mode == CaptureMode::Live {
        s.status.mode = CaptureMode::Paused;
    }
    s.push_log("INFO", format!("Capture stopped on '{}'", iface), None);
}
