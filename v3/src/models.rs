use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum NetworkMode {
    Hotspot,
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum CaptureMode {
    Live,
    Paused,
    Error,
}

#[derive(Clone, Debug, Serialize)]
pub struct NetworkInterface {
    pub name: String,
    pub address: String,
    pub mac: Option<String>,
    pub is_virtual: bool,
    pub is_hotspot_candidate: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct NetworkConfig {
    pub platform: String,
    pub network_mode: NetworkMode,
    pub is_hotspot_active: bool,
    pub iface: String,
    pub subnet: String,
    pub local_ip: String,
    pub local_mac: Option<String>,
    pub gateway_ip: String,
    pub router_ips: Vec<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            platform: std::env::consts::OS.to_string(),
            network_mode: NetworkMode::Local,
            is_hotspot_active: false,
            iface: "auto".to_string(),
            subnet: "10.42.0.".to_string(),
            local_ip: "127.0.0.1".to_string(),
            local_mac: None,
            gateway_ip: "10.42.0.1".to_string(),
            router_ips: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct CaptureError {
    pub message: String,
    pub hint: String,
    pub details: Option<String>,
    pub timestamp_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DebugLogEntry {
    pub timestamp_ms: i64,
    pub level: String, // "INFO" | "WARN" | "ERROR"
    pub message: String,
    pub details: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CaptureStatus {
    pub mode: CaptureMode,
    pub iface: String,
    pub engine: String, // "Linux AF_PACKET" | "Windows SIO_RCVALL"
    pub packets_captured: u64,
    pub parse_errors: u64,
    pub last_error: Option<CaptureError>,
}

impl Default for CaptureStatus {
    fn default() -> Self {
        Self {
            mode: CaptureMode::Paused,
            iface: String::new(),
            engine: if cfg!(windows) {
                "Windows SIO_RCVALL Raw Socket".to_string()
            } else {
                "Linux AF_PACKET Raw Socket".to_string()
            },
            packets_captured: 0,
            parse_errors: 0,
            last_error: None,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AppTag {
    pub name: String,
    pub category: String,
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Serialize)]
pub struct PacketEvent {
    pub id: u64,
    pub timestamp_ms: i64,
    pub length: usize,
    pub src_ip: String,
    pub dst_ip: String,
    pub src_port: Option<u16>,
    pub dst_port: Option<u16>,
    pub protocol: String,
    pub domain: String,
    pub app: AppTag,
    pub info: String,
    pub direction: String, // "upload" | "download" | "other"
    pub client_ip: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceAppUsage {
    pub name: String,
    pub category: String,
    pub color: [u8; 3],
    pub bytes: u64,
    pub packets: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeviceInfo {
    pub ip: String,
    pub mac: String,
    pub hostname: Option<String>,
    pub name: String,
    pub vendor: String,
    pub is_self: bool,
    pub online: bool,
    pub last_seen_ms: i64,
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub upload_pkts: u64,
    pub download_pkts: u64,
    pub rate_bps: u64,
    pub apps: HashMap<String, DeviceAppUsage>,
}

impl DeviceInfo {
    pub fn total_bytes(&self) -> u64 {
        self.upload_bytes + self.download_bytes
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DomainFlow {
    pub device_ip: String,
    pub remote_ip: String,
    pub domain: String,
    pub protocol: String,
    pub app: AppTag,
    pub src_port: Option<u16>,
    pub dst_port: Option<u16>,
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub packet_count: u64,
    pub first_seen_ms: i64,
    pub last_seen_ms: i64,
    pub info: String,
}

impl DomainFlow {
    pub fn total_bytes(&self) -> u64 {
        self.upload_bytes + self.download_bytes
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct AppStat {
    pub name: String,
    pub category: String,
    pub color: [u8; 3],
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub total_bytes: u64,
    pub packet_count: u64,
    pub clients: HashSet<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct GlobalStats {
    pub total_packets: u64,
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub packets_per_sec: u64,
    pub bytes_per_sec: u64,
    pub protocols: HashMap<String, u64>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct RecordingStatus {
    pub active: bool,
    pub filename: String,
    pub format: String,
    pub count: u64,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct SavedRecording {
    pub name: String,
    pub path: std::path::PathBuf,
    pub size_bytes: u64,
}
