#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod classifier;
mod dns_cache;
mod elevate;
mod models;
mod parser;
mod recorder;
mod resolver;
mod state;
mod ui;

use capture::{auto_detect_network, CaptureController};
use state::SharedState;
use std::sync::{Arc, Mutex};
use ui::NetVisionApp;

fn main() -> eframe::Result<()> {
    // Ask for admin / root on its own (UAC on Windows, polkit on Linux) before any window opens.
    elevate::ensure_privileges();

    let (config, interfaces, local_ips) = auto_detect_network();
    let shared_state = Arc::new(Mutex::new(SharedState::new(config, interfaces, local_ips)));

    let mut controller = CaptureController::new(Arc::clone(&shared_state));
    controller.start();

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("NetVision V3 — Native Passive Network Intelligence")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([920.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "NetVision V3",
        native_options,
        Box::new(move |_cc| Ok(Box::new(NetVisionApp::new(shared_state, controller)))),
    )
}
