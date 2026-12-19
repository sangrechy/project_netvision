#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "windows")]
use windows as platform;

use crate::models::{CaptureMode, NetworkConfig, NetworkInterface, NetworkMode};
use crate::state::AppState;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub fn auto_detect_network() -> (NetworkConfig, Vec<NetworkInterface>, HashSet<String>) {
    platform::auto_detect_network()
}

pub struct CaptureController {
    state: AppState,
    stop_flag: Arc<AtomicBool>,
    capture_thread: Option<JoinHandle<()>>,
}

impl CaptureController {
    pub fn new(state: AppState) -> Self {
        // Start background 1s rate ticker + 5s neighbor scanner
        let tick_state = Arc::clone(&state);
        thread::spawn(move || {
            let mut counter: u64 = 0;
            loop {
                thread::sleep(Duration::from_secs(1));
                if let Ok(mut s) = tick_state.lock() {
                    s.tick_1s();
                }
                counter += 1;
                if counter % 5 == 0 {
                    platform::scan_neighbors(&tick_state);
                }
            }
        });

        Self {
            state,
            stop_flag: Arc::new(AtomicBool::new(false)),
            capture_thread: None,
        }
    }

    pub fn start(&mut self) {
        self.stop();
        let iface = {
            let s = self.state.lock().unwrap();
            s.config.iface.clone()
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.stop_flag = Arc::clone(&stop);
        let st = Arc::clone(&self.state);
        self.capture_thread = Some(thread::spawn(move || {
            platform::run_capture_loop(iface, stop, st);
        }));
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.capture_thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut s) = self.state.lock() {
            if s.status.mode == CaptureMode::Live {
                s.status.mode = CaptureMode::Paused;
            }
        }
    }

    pub fn switch_interface(&mut self, iface_name: &str) {
        let (ifaces, local_ips) = platform::list_interfaces();
        if let Ok(mut s) = self.state.lock() {
            s.interfaces = ifaces.clone();
            s.local_ips = local_ips;
            s.config.iface = iface_name.to_string();
            if let Some(matched) = ifaces.iter().find(|i| i.name == iface_name) {
                s.config.subnet = platform::get_subnet_from_ip(&matched.address);
                s.config.local_ip = matched.address.clone();
                s.config.local_mac = matched.mac.clone();
                s.config.is_hotspot_active = matched.is_hotspot_candidate;
                s.config.network_mode = if matched.is_hotspot_candidate {
                    NetworkMode::Hotspot
                } else {
                    NetworkMode::Local
                };
                s.config.gateway_ip = matched.address.clone();
            }
            s.devices.clear();
            s.flows.clear();
            s.ensure_self_device();
        }
        platform::scan_neighbors(&self.state);
        self.start();
    }

    #[allow(dead_code)]
    pub fn update_subnet(&mut self, raw_subnet: &str) {
        let mut normalized = raw_subnet.trim().trim_end_matches('*').to_string();
        if !normalized.is_empty() && !normalized.ends_with('.') {
            normalized.push('.');
        }
        if normalized.is_empty() {
            return;
        }
        if let Ok(mut s) = self.state.lock() {
            s.config.subnet = normalized.clone();
            s.config.gateway_ip = format!("{}1", normalized);
        }
        platform::scan_neighbors(&self.state);
    }
}

impl Drop for CaptureController {
    fn drop(&mut self) {
        self.stop();
    }
}
