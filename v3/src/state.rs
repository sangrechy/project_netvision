use crate::classifier::lookup_vendor;
use crate::models::{
    AppStat, CaptureError, CaptureMode, CaptureStatus, DebugLogEntry, DeviceAppUsage, DeviceInfo,
    DomainFlow, GlobalStats, NetworkConfig, NetworkInterface, NetworkMode, PacketEvent,
    RecordingStatus, SavedRecording,
};
use crate::recorder::PacketRecorder;
use chrono::Utc;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

const MAX_PACKETS: usize = 300;
const MAX_FLOWS: usize = 500;
const ROLLING_WINDOW_MS: i64 = 5000;
const MAX_DEBUG_LOGS: usize = 120;

pub struct SharedState {
    pub config: NetworkConfig,
    pub interfaces: Vec<NetworkInterface>,
    pub local_ips: HashSet<String>,
    pub status: CaptureStatus,
    pub stats: GlobalStats,
    pub devices: HashMap<String, DeviceInfo>,
    pub apps: HashMap<String, AppStat>,
    pub flows: HashMap<(String, String), DomainFlow>,
    pub packets: VecDeque<PacketEvent>,
    pub debug_logs: VecDeque<DebugLogEntry>,
    pub recorder: PacketRecorder,
    rate_pkts: u64,
    rate_bytes: u64,
    device_rate_acc: HashMap<String, u64>,
}

pub type AppState = Arc<Mutex<SharedState>>;

impl SharedState {
    pub fn new(config: NetworkConfig, interfaces: Vec<NetworkInterface>, local_ips: HashSet<String>) -> Self {
        let mut status = CaptureStatus::default();
        status.iface = config.iface.clone();
        let mut state = Self {
            config,
            interfaces,
            local_ips,
            status,
            stats: GlobalStats::default(),
            devices: HashMap::new(),
            apps: HashMap::new(),
            flows: HashMap::new(),
            packets: VecDeque::with_capacity(MAX_PACKETS),
            debug_logs: VecDeque::with_capacity(MAX_DEBUG_LOGS),
            recorder: PacketRecorder::new(),
            rate_pkts: 0,
            rate_bytes: 0,
            device_rate_acc: HashMap::new(),
        };
        state.ensure_self_device();
        state
    }

    pub fn push_log(&mut self, level: &str, message: impl Into<String>, details: Option<String>) {
        let entry = DebugLogEntry {
            timestamp_ms: Utc::now().timestamp_millis(),
            level: level.to_string(),
            message: message.into(),
            details,
        };
        self.debug_logs.push_front(entry);
        while self.debug_logs.len() > MAX_DEBUG_LOGS {
            self.debug_logs.pop_back();
        }
    }

    pub fn set_error(&mut self, message: impl Into<String>, hint: impl Into<String>, details: Option<String>) {
        let msg = message.into();
        let h = hint.into();
        self.status.mode = CaptureMode::Error;
        self.status.last_error = Some(CaptureError {
            message: msg.clone(),
            hint: h.clone(),
            details: details.clone(),
            timestamp_ms: Utc::now().timestamp_millis(),
        });
        self.push_log("ERROR", msg, details.or(Some(h)));
    }

    pub fn ensure_self_device(&mut self) {
        if self.config.network_mode != NetworkMode::Local {
            return;
        }
        let ip = self.config.local_ip.clone();
        if ip.is_empty() || ip == "127.0.0.1" {
            return;
        }
        let hostname = get_system_hostname();
        let mac = self.config.local_mac.clone().unwrap_or_else(|| "Local Adapter".to_string());
        let vendor_lookup = lookup_vendor(&mac);
        let vendor = if vendor_lookup == "Unknown Vendor" {
            format!("{} Host", if cfg!(windows) { "Windows" } else { "Linux" })
        } else {
            vendor_lookup
        };
        let now = Utc::now().timestamp_millis();

        self.devices
            .entry(ip.clone())
            .and_modify(|d| {
                d.is_self = true;
                d.name = format!("{} (This Device)", hostname);
                d.online = true;
                d.last_seen_ms = now;
            })
            .or_insert_with(|| DeviceInfo {
                ip,
                mac,
                hostname: Some(hostname.clone()),
                name: format!("{} (This Device)", hostname),
                vendor,
                is_self: true,
                online: true,
                last_seen_ms: now,
                upload_bytes: 0,
                download_bytes: 0,
                upload_pkts: 0,
                download_pkts: 0,
                rate_bps: 0,
                apps: HashMap::new(),
            });
    }

    pub fn upsert_neighbor(&mut self, ip: String, mac: String, hostname: Option<String>) {
        if self.config.network_mode != NetworkMode::Hotspot {
            return;
        }
        let now = Utc::now().timestamp_millis();
        let vendor = lookup_vendor(&mac);
        self.devices
            .entry(ip.clone())
            .and_modify(|d| {
                d.last_seen_ms = now;
                d.online = true;
                if d.mac == "Unknown" && !mac.is_empty() {
                    d.mac = mac.clone();
                    d.vendor = vendor.clone();
                }
                if let Some(ref h) = hostname {
                    if d.hostname.is_none() {
                        d.hostname = Some(h.clone());
                        d.name = h.clone();
                    }
                }
            })
            .or_insert_with(|| {
                let name = hostname.clone().unwrap_or_else(|| {
                    if vendor != "Unknown Vendor" && !vendor.contains("Randomized") {
                        format!("{} Device", vendor)
                    } else {
                        format!("Host-{}", ip.rsplit('.').next().unwrap_or("?"))
                    }
                });
                DeviceInfo {
                    ip,
                    mac,
                    hostname,
                    name,
                    vendor,
                    is_self: false,
                    online: true,
                    last_seen_ms: now,
                    upload_bytes: 0,
                    download_bytes: 0,
                    upload_pkts: 0,
                    download_pkts: 0,
                    rate_bps: 0,
                    apps: HashMap::new(),
                }
            });
    }

    pub fn update_hostname(&mut self, ip: &str, hostname: &str) {
        if let Some(dev) = self.devices.get_mut(ip) {
            if !dev.is_self && dev.hostname.is_none() {
                dev.hostname = Some(hostname.to_string());
                dev.name = hostname.to_string();
            }
        }
    }

    pub fn ingest_packet(&mut self, pkt: PacketEvent) {
        let len = pkt.length as u64;
        self.status.packets_captured += 1;
        self.stats.total_packets += 1;
        self.rate_pkts += 1;
        self.rate_bytes += len;

        if pkt.direction == "upload" {
            self.stats.upload_bytes += len;
        } else {
            self.stats.download_bytes += len;
        }

        *self.stats.protocols.entry(pkt.protocol.clone()).or_insert(0) += 1;

        // Per-device tracking
        if let Some(ref client_ip) = pkt.client_ip {
            let now = pkt.timestamp_ms;
            if self.config.network_mode == NetworkMode::Local && client_ip == &self.config.local_ip {
                if !self.devices.contains_key(client_ip) {
                    self.ensure_self_device();
                }
            } else if self.config.network_mode == NetworkMode::Hotspot && !self.devices.contains_key(client_ip) {
                self.upsert_neighbor(client_ip.clone(), "Unknown".to_string(), None);
            }

            if let Some(dev) = self.devices.get_mut(client_ip) {
                dev.last_seen_ms = now;
                dev.online = true;
                if pkt.direction == "upload" {
                    dev.upload_bytes += len;
                    dev.upload_pkts += 1;
                } else {
                    dev.download_bytes += len;
                    dev.download_pkts += 1;
                }
                *self.device_rate_acc.entry(client_ip.clone()).or_insert(0) += len;

                let app_entry = dev.apps.entry(pkt.app.name.clone()).or_insert_with(|| DeviceAppUsage {
                    name: pkt.app.name.clone(),
                    category: pkt.app.category.clone(),
                    color: pkt.app.color,
                    bytes: 0,
                    packets: 0,
                });
                app_entry.bytes += len;
                app_entry.packets += 1;
            }
        }

        // Global app tracking
        let app_entry = self.apps.entry(pkt.app.name.clone()).or_insert_with(|| AppStat {
            name: pkt.app.name.clone(),
            category: pkt.app.category.clone(),
            color: pkt.app.color,
            upload_bytes: 0,
            download_bytes: 0,
            total_bytes: 0,
            packet_count: 0,
            clients: HashSet::new(),
        });
        app_entry.total_bytes += len;
        app_entry.packet_count += 1;
        if pkt.direction == "upload" {
            app_entry.upload_bytes += len;
        } else {
            app_entry.download_bytes += len;
        }
        if let Some(ref c) = pkt.client_ip {
            app_entry.clients.insert(c.clone());
        }

        // Domain grouping: one row per (device_ip, domain)
        let is_upload = pkt.direction == "upload";
        let device_ip = pkt.client_ip.clone().unwrap_or_else(|| {
            if is_upload {
                pkt.src_ip.clone()
            } else {
                pkt.dst_ip.clone()
            }
        });
        let remote_ip = if pkt.src_ip == device_ip {
            pkt.dst_ip.clone()
        } else {
            pkt.src_ip.clone()
        };
        let domain_key = pkt.domain.to_ascii_lowercase();
        let flow_key = (device_ip.clone(), domain_key);

        // If this packet has a resolved domain, fold any earlier IP-only row for the same remote IP into it
        let resolved = pkt.domain.parse::<std::net::IpAddr>().is_err();
        let mut inherited: Option<DomainFlow> = None;
        if resolved {
            let ip_key = (device_ip.clone(), remote_ip.to_ascii_lowercase());
            if ip_key != flow_key {
                inherited = self.flows.remove(&ip_key);
            }
        }
        if let Some(old) = inherited {
            self.flows.entry(flow_key.clone()).or_insert_with(|| DomainFlow {
                domain: pkt.domain.clone(),
                ..old
            });
        }

        self.flows
            .entry(flow_key)
            .and_modify(|f| {
                f.last_seen_ms = pkt.timestamp_ms;
                f.packet_count += 1;
                if is_upload {
                    f.upload_bytes += len;
                } else {
                    f.download_bytes += len;
                }
                if proto_priority(&pkt.protocol) >= proto_priority(&f.protocol) {
                    f.protocol = pkt.protocol.clone();
                }
                if pkt.app.name != "Other" && f.app.name == "Other" {
                    f.app = pkt.app.clone();
                }
                if is_rich_info(&pkt.info) || !is_rich_info(&f.info) {
                    f.info = pkt.info.clone();
                }
                if !remote_ip.is_empty() {
                    f.remote_ip = remote_ip.clone();
                }
                if pkt.dst_port.is_some() {
                    f.dst_port = pkt.dst_port;
                }
            })
            .or_insert_with(|| DomainFlow {
                device_ip,
                remote_ip,
                domain: pkt.domain.clone(),
                protocol: pkt.protocol.clone(),
                app: pkt.app.clone(),
                src_port: pkt.src_port,
                dst_port: pkt.dst_port,
                upload_bytes: if is_upload { len } else { 0 },
                download_bytes: if is_upload { 0 } else { len },
                packet_count: 1,
                first_seen_ms: pkt.timestamp_ms,
                last_seen_ms: pkt.timestamp_ms,
                info: pkt.info.clone(),
            });

        if self.flows.len() > MAX_FLOWS {
            if let Some(oldest_key) = self
                .flows
                .iter()
                .min_by_key(|(_, f)| f.last_seen_ms)
                .map(|(k, _)| k.clone())
            {
                self.flows.remove(&oldest_key);
            }
        }

        // Record to disk if active
        self.recorder.write_packet(&pkt);

        // Rolling 5s packet buffer
        self.packets.push_front(pkt);
        while self.packets.len() > MAX_PACKETS {
            self.packets.pop_back();
        }
    }

    pub fn tick_1s(&mut self) {
        self.stats.packets_per_sec = self.rate_pkts;
        self.stats.bytes_per_sec = self.rate_bytes;
        self.rate_pkts = 0;
        self.rate_bytes = 0;

        let now = Utc::now().timestamp_millis();
        for (ip, dev) in self.devices.iter_mut() {
            dev.rate_bps = self.device_rate_acc.remove(ip).unwrap_or(0);
            if !dev.is_self && now - dev.last_seen_ms > 35_000 {
                dev.online = false;
            }
        }
        self.device_rate_acc.clear();

        // Prune packets older than 5 seconds
        let cutoff = now - ROLLING_WINDOW_MS;
        while let Some(back) = self.packets.back() {
            if back.timestamp_ms < cutoff {
                self.packets.pop_back();
            } else {
                break;
            }
        }
    }

    pub fn clear_stats(&mut self) {
        self.stats = GlobalStats::default();
        self.apps.clear();
        self.flows.clear();
        self.packets.clear();
        self.device_rate_acc.clear();
        for dev in self.devices.values_mut() {
            dev.upload_bytes = 0;
            dev.download_bytes = 0;
            dev.upload_pkts = 0;
            dev.download_pkts = 0;
            dev.rate_bps = 0;
            dev.apps.clear();
        }
    }

    pub fn recording_status(&self) -> RecordingStatus {
        self.recorder.status()
    }

    #[allow(dead_code)]
    pub fn saved_recordings(&self) -> Vec<SavedRecording> {
        self.recorder.list_saved()
    }
}

fn proto_priority(proto: &str) -> u8 {
    match proto {
        "HTTP" | "HTTP2" | "TLS" | "QUIC" | "DNS" | "DHCP" => 3,
        "ICMP" | "ICMPv6" => 2,
        "TCP" | "UDP" => 1,
        _ => 0,
    }
}

fn is_rich_info(info: &str) -> bool {
    info.starts_with("SNI:")
        || info.starts_with("DNS ")
        || info.starts_with("HTTP ")
        || info.starts_with("QUIC ")
        || info.starts_with("DHCP ")
}

fn get_system_hostname() -> String {
    if let Ok(h) = std::env::var("HOSTNAME") {
        if !h.trim().is_empty() {
            return h.trim().to_string();
        }
    }
    if let Ok(h) = std::env::var("COMPUTERNAME") {
        if !h.trim().is_empty() {
            return h.trim().to_string();
        }
    }
    if let Ok(content) = std::fs::read_to_string("/etc/hostname") {
        let trimmed = content.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "This-Device".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppTag;

    #[test]
    fn groups_same_ip_and_domain_across_timestamps() {
        let mut state = SharedState::new(NetworkConfig::default(), vec![], HashSet::new());
        let app = AppTag {
            name: "YouTube".into(),
            category: "Video".into(),
            color: [255, 0, 0],
        };
        state.ingest_packet(PacketEvent {
            id: 1,
            timestamp_ms: 1000,
            length: 500,
            src_ip: "10.0.0.5".into(),
            dst_ip: "142.250.1.1".into(),
            src_port: Some(50000),
            dst_port: Some(443),
            protocol: "TLS".into(),
            domain: "youtube.com".into(),
            app: app.clone(),
            info: "SNI: youtube.com".into(),
            direction: "upload".into(),
            client_ip: Some("10.0.0.5".into()),
        });
        state.ingest_packet(PacketEvent {
            id: 2,
            timestamp_ms: 4000,
            length: 1500,
            src_ip: "142.250.1.1".into(),
            dst_ip: "10.0.0.5".into(),
            src_port: Some(443),
            dst_port: Some(50000),
            protocol: "TCP".into(),
            domain: "youtube.com".into(),
            app,
            info: "TCP 443 -> 50000".into(),
            direction: "download".into(),
            client_ip: Some("10.0.0.5".into()),
        });

        assert_eq!(state.flows.len(), 1);
        let flow = state.flows.values().next().unwrap();
        assert_eq!(flow.packet_count, 2);
        assert_eq!(flow.upload_bytes, 500);
        assert_eq!(flow.download_bytes, 1500);
        assert_eq!(flow.first_seen_ms, 1000);
        assert_eq!(flow.last_seen_ms, 4000);
        assert_eq!(flow.protocol, "TLS");
        assert_eq!(flow.info, "SNI: youtube.com");
    }
}
