pub mod theme;

use crate::capture::CaptureController;
use crate::models::{CaptureMode, DeviceInfo, DomainFlow, NetworkMode};
use crate::state::AppState;
use chrono::{Local, TimeZone};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Rounding, Sense, Stroke, Vec2};
use std::time::Duration;
use theme::*;

pub struct NetVisionApp {
    state: AppState,
    controller: CaptureController,
    theme_applied: bool,
    selected_ip: Option<String>,
    rec_format: String,
    search_query: String,
    show_debug_modal: bool,
    inspected_flow: Option<DomainFlow>,
}

impl NetVisionApp {
    pub fn new(state: AppState, controller: CaptureController) -> Self {
        Self {
            state,
            controller,
            theme_applied: false,
            selected_ip: None,
            rec_format: "json".to_string(),
            search_query: String::new(),
            show_debug_modal: false,
            inspected_flow: None,
        }
    }
}

fn draw_radar_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    p.circle_stroke(c, 8.0, Stroke::new(0.8_f32, GREEN.linear_multiply(0.35)));
    p.circle_stroke(c, 5.0, Stroke::new(0.8_f32, GREEN.linear_multiply(0.6)));
    p.circle_stroke(c, 2.5, Stroke::new(0.8_f32, GREEN));
    p.circle_filled(c, 1.2, GREEN);
    p.line_segment([Pos2::new(c.x, c.y - 8.0), Pos2::new(c.x, c.y - 5.0)], Stroke::new(0.8_f32, GREEN));
    p.line_segment([Pos2::new(c.x, c.y + 5.0), Pos2::new(c.x, c.y + 8.0)], Stroke::new(0.8_f32, GREEN));
    p.line_segment([Pos2::new(c.x - 8.0, c.y), Pos2::new(c.x - 5.0, c.y)], Stroke::new(0.8_f32, GREEN));
    p.line_segment([Pos2::new(c.x + 5.0, c.y), Pos2::new(c.x + 8.0, c.y)], Stroke::new(0.8_f32, GREEN));
}

fn draw_led(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 2.0), Sense::hover());
    ui.painter_at(rect).circle_filled(rect.center(), radius, color);
}

fn cyber_btn(ui: &mut egui::Ui, label: &str, color: Color32) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).monospace().size(11.0).color(color))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0_f32, color))
        .rounding(Rounding::same(2.0));
    ui.add(btn)
}

fn fmt_time(ts_ms: i64) -> String {
    Local
        .timestamp_millis_opt(ts_ms)
        .single()
        .map(|dt| dt.format("%H:%M:%S").to_string())
        .unwrap_or_default()
}

fn fmt_duration(ms: i64) -> String {
    let s = (ms.max(0) / 1000) as u64;
    if s < 60 {
        format!("{}s", s)
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}

fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(format!("◈ {}", title)).monospace().size(10.0).color(TEXT_DIM));
    ui.add_space(3.0);
}

fn stat_tile(ui: &mut egui::Ui, width: f32, label: &str, value: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 50.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect(rect, Rounding::same(3.0), BG_CARD, Stroke::new(1.0_f32, BORDER));
    p.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 15.0),
        Align2::LEFT_CENTER,
        label,
        FontId::monospace(9.0),
        TEXT_DIM,
    );
    p.text(
        Pos2::new(rect.left() + 10.0, rect.top() + 33.0),
        Align2::LEFT_CENTER,
        value,
        FontId::monospace(14.0),
        color,
    );
}

fn kv_row(ui: &mut egui::Ui, key: &str, value: &str, color: Color32, copy: bool) {
    ui.label(RichText::new(key).monospace().size(10.0).color(TEXT_DIM));
    ui.label(RichText::new(value).monospace().size(11.0).color(color));
    if copy {
        if ui
            .add(egui::Button::new(RichText::new("⧉").size(11.0).color(TEXT_DIM)).frame(false))
            .on_hover_text("Copy")
            .clicked()
        {
            ui.ctx().copy_text(value.to_string());
        }
    } else {
        ui.label("");
    }
    ui.end_row();
}

/// Draws the flow details window. Returns false when the user closed it.
fn draw_flow_inspector(ctx: &egui::Context, flow: &DomainFlow) -> bool {
    let mut keep_open = true;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        keep_open = false;
    }

    egui::Window::new("flow_inspector")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(460.0, 0.0))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(
            egui::Frame::none()
                .fill(BG_PANEL)
                .stroke(Stroke::new(1.0_f32, GREEN_DIM))
                .rounding(Rounding::same(4.0))
                .inner_margin(egui::Margin::same(14.0)),
        )
        .show(ctx, |ui| {
            let inner_w = ui.available_width();

            // Header: domain + close
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(RichText::new(&flow.domain).monospace().size(15.0).strong().color(CYAN))
                        .truncate(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if cyber_btn(ui, "✕", TEXT_DIM).on_hover_text("Close (Esc)").clicked() {
                        keep_open = false;
                    }
                });
            });

            // Protocol badge + app
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let (fg, bg, brd) = proto_badge_colors(&flow.protocol);
                egui::Frame::none()
                    .fill(bg)
                    .stroke(Stroke::new(1.0_f32, brd))
                    .rounding(Rounding::same(2.0))
                    .inner_margin(egui::Margin::symmetric(6.0, 1.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&flow.protocol).monospace().size(10.0).strong().color(fg));
                    });
                ui.label(
                    RichText::new(format!("{} · {}", flow.app.name, flow.app.category))
                        .monospace()
                        .size(10.5)
                        .color(TEXT_DIM),
                );
            });

            // Stat tiles
            ui.add_space(12.0);
            let gap = 8.0;
            let tile_w = (inner_w - gap * 3.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                stat_tile(ui, tile_w, "UPLOAD", &format_bytes(flow.upload_bytes), AMBER);
                stat_tile(ui, tile_w, "DOWNLOAD", &format_bytes(flow.download_bytes), CYAN);
                stat_tile(ui, tile_w, "TOTAL", &format_bytes(flow.total_bytes()), GREEN);
                stat_tile(ui, tile_w, "PACKETS", &flow.packet_count.to_string(), TEXT);
            });

            // Upload / download ratio bar
            ui.add_space(8.0);
            let total = flow.total_bytes().max(1) as f32;
            let up_frac = (flow.upload_bytes as f32 / total).clamp(0.0, 1.0);
            let (bar, _) = ui.allocate_exact_size(Vec2::new(inner_w, 6.0), Sense::hover());
            let p = ui.painter_at(bar);
            p.rect_filled(bar, Rounding::same(3.0), CYAN.linear_multiply(0.7));
            if up_frac > 0.0 {
                let up_rect = Rect::from_min_size(bar.min, Vec2::new((bar.width() * up_frac).max(3.0), bar.height()));
                p.rect_filled(up_rect, Rounding::same(3.0), AMBER);
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("↑ {:.0}%", up_frac * 100.0))
                        .monospace()
                        .size(9.5)
                        .color(AMBER),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("↓ {:.0}%", (1.0 - up_frac) * 100.0))
                            .monospace()
                            .size(9.5)
                            .color(CYAN),
                    );
                });
            });

            // Endpoints
            section_title(ui, "ENDPOINTS");
            let port = |p: Option<u16>| p.map(|v| format!(":{}", v)).unwrap_or_default();
            egui::Grid::new("nv_flow_endpoints")
                .num_columns(3)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    kv_row(ui, "DEVICE", &format!("{}{}", flow.device_ip, port(flow.src_port)), TEXT, true);
                    kv_row(ui, "REMOTE", &format!("{}{}", flow.remote_ip, port(flow.dst_port)), TEXT, true);
                    kv_row(ui, "DOMAIN", &flow.domain, CYAN, true);
                });

            // Timing
            section_title(ui, "TIMING");
            let dur_ms = flow.last_seen_ms - flow.first_seen_ms;
            let avg_pkt = flow.total_bytes() / flow.packet_count.max(1);
            let avg_rate = if dur_ms >= 1000 {
                format!("{}/s", format_bytes(flow.total_bytes() * 1000 / dur_ms as u64))
            } else {
                "—".to_string()
            };
            egui::Grid::new("nv_flow_timing")
                .num_columns(3)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    kv_row(ui, "FIRST SEEN", &fmt_time(flow.first_seen_ms), TEXT_DIM, false);
                    kv_row(ui, "LAST SEEN", &fmt_time(flow.last_seen_ms), TEXT_DIM, false);
                    kv_row(ui, "DURATION", &fmt_duration(dur_ms), TEXT_DIM, false);
                    kv_row(ui, "AVG PACKET", &format_bytes(avg_pkt), TEXT_DIM, false);
                    kv_row(ui, "AVG RATE", &avg_rate, TEXT_DIM, false);
                });

            // Payload
            section_title(ui, "PAYLOAD PREVIEW");
            egui::Frame::none()
                .fill(BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .rounding(Rounding::same(3.0))
                .inner_margin(egui::Margin::same(8.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(&flow.info).monospace().size(10.5).color(AMBER)).wrap());
                });
        });

    keep_open
}


fn draw_all_traffic_card(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    device_count: usize,
    total_bytes: u64,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
    let p = ui.painter_at(rect);

    let bg = if selected {
        BG_CARD_SELECTED
    } else if resp.hovered() {
        Color32::from_rgb(13, 30, 36)
    } else {
        BG_CARD
    };
    let border = if selected { GREEN } else if resp.hovered() { GREEN_DIM } else { BORDER };
    p.rect(rect, Rounding::same(3.0), bg, Stroke::new(1.0_f32, border));

    let pad = 10.0;
    let inner = rect.shrink2(Vec2::new(pad, 6.0));
    let cp = p.with_clip_rect(inner);

    cp.text(
        Pos2::new(inner.left(), inner.top() + 8.0),
        Align2::LEFT_CENTER,
        "All Traffic",
        FontId::monospace(12.0),
        if selected { GREEN } else { TEXT },
    );
    cp.text(
        Pos2::new(inner.right(), inner.top() + 8.0),
        Align2::RIGHT_CENTER,
        format_bytes(total_bytes),
        FontId::monospace(10.0),
        TEXT_DIM,
    );
    cp.text(
        Pos2::new(inner.left(), inner.top() + 24.0),
        Align2::LEFT_CENTER,
        format!("Show all devices ({})", device_count),
        FontId::monospace(9.5),
        TEXT_MUTED,
    );

    resp
}

fn draw_device_card(ui: &mut egui::Ui, width: f32, dev: &DeviceInfo, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 96.0), Sense::click());
    let p = ui.painter_at(rect);

    let bg = if selected {
        BG_CARD_SELECTED
    } else if resp.hovered() {
        Color32::from_rgb(13, 30, 36)
    } else {
        BG_CARD
    };
    let border = if selected { GREEN } else if resp.hovered() { GREEN_DIM } else { BORDER };
    p.rect(rect, Rounding::same(3.0), bg, Stroke::new(1.0_f32, border));

    let inner = rect.shrink2(Vec2::new(10.0, 7.0));
    let x0 = inner.left();
    let x1 = inner.right();
    let y0 = inner.top();

    // Row 1: LED + Device Name (strictly clipped)
    let led_col = if dev.online { GREEN } else { TEXT_MUTED };
    p.circle_filled(Pos2::new(x0 + 3.5, y0 + 7.0), 3.0, led_col);
    let name_clip = Rect::from_min_max(Pos2::new(x0 + 11.0, y0), Pos2::new(x1, y0 + 16.0));
    p.with_clip_rect(name_clip).text(
        Pos2::new(x0 + 11.0, y0 + 7.0),
        Align2::LEFT_CENTER,
        &dev.name,
        FontId::monospace(11.0),
        if selected { GREEN } else { TEXT },
    );

    // Row 2: Vendor (clipped)
    let vendor_txt = if !dev.vendor.is_empty() && dev.vendor != "Unknown Vendor" {
        dev.vendor.as_str()
    } else if dev.is_self {
        "Local Host"
    } else {
        "Network Device"
    };
    let vendor_clip = Rect::from_min_max(Pos2::new(x0, y0 + 16.0), Pos2::new(x1, y0 + 30.0));
    p.with_clip_rect(vendor_clip).text(
        Pos2::new(x0, y0 + 23.0),
        Align2::LEFT_CENTER,
        vendor_txt,
        FontId::monospace(9.5),
        TEXT_DIM,
    );

    // Row 3: IP (left) + live speed (right)
    let ip_clip = Rect::from_min_max(Pos2::new(x0, y0 + 31.0), Pos2::new(x1 - 54.0, y0 + 46.0));
    p.with_clip_rect(ip_clip).text(
        Pos2::new(x0, y0 + 38.0),
        Align2::LEFT_CENTER,
        &dev.ip,
        FontId::monospace(10.5),
        CYAN,
    );
    if dev.rate_bps > 0 {
        p.with_clip_rect(inner).text(
            Pos2::new(x1, y0 + 38.0),
            Align2::RIGHT_CENTER,
            format!("{}/s", format_bytes(dev.rate_bps)),
            FontId::monospace(9.0),
            GREEN_DIM,
        );
    }

    // Row 4: MAC address (clipped)
    let mac_clip = Rect::from_min_max(Pos2::new(x0, y0 + 47.0), Pos2::new(x1, y0 + 60.0));
    p.with_clip_rect(mac_clip).text(
        Pos2::new(x0, y0 + 53.0),
        Align2::LEFT_CENTER,
        dev.mac.to_uppercase(),
        FontId::monospace(8.5),
        TEXT_MUTED,
    );

    // Row 5: Upload (left) + Download (right)
    p.with_clip_rect(inner).text(
        Pos2::new(x0, y0 + 67.0),
        Align2::LEFT_CENTER,
        format!("↑ {}", format_bytes(dev.upload_bytes)),
        FontId::monospace(9.0),
        AMBER,
    );
    p.with_clip_rect(inner).text(
        Pos2::new(x1, y0 + 67.0),
        Align2::RIGHT_CENTER,
        format!("↓ {}", format_bytes(dev.download_bytes)),
        FontId::monospace(9.0),
        CYAN,
    );

    // Row 6: Thin 3px traffic bar
    let total = dev.total_bytes();
    let pct = (total as f32 / (50.0 * 1024.0 * 1024.0)).clamp(0.02, 1.0);
    let bar_col = if pct > 0.7 {
        RED
    } else if pct > 0.4 {
        AMBER
    } else {
        GREEN
    };
    let bar_rect = Rect::from_min_max(Pos2::new(x0, y0 + 77.0), Pos2::new(x1, y0 + 80.0));
    p.rect_filled(bar_rect, Rounding::same(1.5), BG);
    let fill_w = (bar_rect.width() * pct).max(3.0);
    let fill_rect = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 3.0));
    p.rect_filled(fill_rect, Rounding::same(1.5), bar_col);

    resp
}

impl eframe::App for NetVisionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_applied {
            apply_v1_theme(ctx);
            self.theme_applied = true;
        }
        ctx.request_repaint_after(Duration::from_millis(120));

        // Snapshot state quickly so the mutex is never held during painting
        let (config, interfaces, status, stats, mut devices, mut flows, debug_logs, rec_status) = {
            let s = self.state.lock().unwrap();
            (
                s.config.clone(),
                s.interfaces.clone(),
                s.status.clone(),
                s.stats.clone(),
                s.devices.values().cloned().collect::<Vec<_>>(),
                s.flows.values().cloned().collect::<Vec<_>>(),
                s.debug_logs.iter().cloned().collect::<Vec<_>>(),
                s.recording_status(),
            )
        };

        devices.sort_by(|a, b| {
            b.is_self
                .cmp(&a.is_self)
                .then(b.online.cmp(&a.online))
                .then(b.total_bytes().cmp(&a.total_bytes()))
        });

        // Stable ordering: newest domain first; existing rows never reshuffle while counters update
        flows.sort_by(|a, b| {
            b.first_seen_ms
                .cmp(&a.first_seen_ms)
                .then_with(|| a.device_ip.cmp(&b.device_ip))
                .then_with(|| a.domain.cmp(&b.domain))
        });

        let mut switch_iface_req: Option<String> = None;
        let mut toggle_capture_req: Option<bool> = None;
        let mut start_rec_req: Option<String> = None;
        let mut stop_rec_req = false;
        let mut clear_stats_req = false;
        let mut clear_logs_req = false;
        let mut retry_capture_req = false;

        let is_live = status.mode == CaptureMode::Live;

        // ── 1. TOPBAR ────────────────────────────────────────────────────────
        egui::TopBottomPanel::top("nv_topbar")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::symmetric(12.0, 7.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_radar_icon(ui);
                    ui.label(RichText::new("NETVISION").monospace().size(14.5).strong().color(GREEN));
                    ui.label(RichText::new("V3").monospace().size(10.0).color(TEXT_MUTED));
                    ui.label(RichText::new("│").color(BORDER));

                    let (led_col, st_txt) = match status.mode {
                        CaptureMode::Live => (GREEN, "LIVE"),
                        CaptureMode::Paused => (AMBER, "IDLE"),
                        CaptureMode::Error => (RED, "ERR"),
                    };
                    draw_led(ui, led_col, 3.5);
                    ui.label(RichText::new(st_txt).monospace().size(11.0).strong().color(led_col));
                    ui.label(RichText::new("│").color(BORDER));

                    ui.label(RichText::new("DEV").monospace().size(10.0).color(TEXT_DIM));
                    ui.label(RichText::new(devices.len().to_string()).monospace().size(11.0).strong().color(GREEN));
                    ui.label(RichText::new("│").color(BORDER));

                    ui.label(RichText::new(&config.iface).monospace().size(11.0).color(CYAN));
                    ui.label(RichText::new("│").color(BORDER));

                    let mode_tag = if config.network_mode == NetworkMode::Hotspot {
                        "HOTSPOT"
                    } else {
                        "LOCAL"
                    };
                    ui.label(RichText::new(mode_tag).monospace().size(10.0).color(TEXT_DIM));

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let clock = Local::now().format("%H:%M:%S").to_string();
                        ui.label(RichText::new(clock).monospace().size(11.0).color(TEXT_DIM));
                        ui.label(RichText::new("│").color(BORDER));

                        if cyber_btn(ui, "DBG", if status.mode == CaptureMode::Error { RED } else { TEXT_DIM }).clicked() {
                            self.show_debug_modal = true;
                        }
                        if cyber_btn(ui, "CLR", TEXT_DIM).on_hover_text("Clear traffic & counters").clicked() {
                            clear_stats_req = true;
                        }

                        if !rec_status.active {
                            if cyber_btn(ui, "● REC", AMBER).clicked() {
                                start_rec_req = Some(self.rec_format.clone());
                            }
                        } else if cyber_btn(ui, &format!("■ REC ({})", rec_status.count), RED).clicked() {
                            stop_rec_req = true;
                        }

                        egui::ComboBox::from_id_salt("nv_rec_fmt")
                            .selected_text(RichText::new(self.rec_format.to_uppercase()).monospace().size(10.5))
                            .width(52.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.rec_format, "json".to_string(), "JSON");
                                ui.selectable_value(&mut self.rec_format, "csv".to_string(), "CSV");
                            });

                        ui.label(RichText::new("│").color(BORDER));

                        if !is_live {
                            if cyber_btn(ui, "▶ START", GREEN).clicked() {
                                toggle_capture_req = Some(true);
                            }
                        } else if cyber_btn(ui, "■ STOP", RED).clicked() {
                            toggle_capture_req = Some(false);
                        }

                        egui::ComboBox::from_id_salt("nv_iface_sel")
                            .selected_text(RichText::new(&config.iface).monospace().size(10.5))
                            .width(104.0)
                            .show_ui(ui, |ui| {
                                for iface in &interfaces {
                                    let lbl = format!("{} ({})", iface.name, iface.address);
                                    if ui.selectable_label(config.iface == iface.name, lbl).clicked() {
                                        switch_iface_req = Some(iface.name.clone());
                                    }
                                }
                            });
                    });
                });
            });

        // ── 2. FOOTER BAR ────────────────────────────────────────────────────
        egui::TopBottomPanel::bottom("nv_footer")
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::symmetric(12.0, 5.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let tcp = *stats.protocols.get("TCP").unwrap_or(&0);
                    let udp = *stats.protocols.get("UDP").unwrap_or(&0);
                    let dns = *stats.protocols.get("DNS").unwrap_or(&0);
                    let tls = *stats.protocols.get("TLS").unwrap_or(&0);
                    let http = *stats.protocols.get("HTTP").unwrap_or(&0) + *stats.protocols.get("HTTP2").unwrap_or(&0);
                    let quic = *stats.protocols.get("QUIC").unwrap_or(&0);
                    let other = stats
                        .total_packets
                        .saturating_sub(tcp + udp + dns + tls + http + quic);

                    let items = [
                        ("TCP", tcp, GREEN),
                        ("UDP", udp, TEAL),
                        ("DNS", dns, CYAN),
                        ("TLS", tls, AMBER),
                        ("HTTP", http, PURPLE),
                        ("QUIC", quic, PINK),
                        ("OTHER", other, ORANGE),
                    ];
                    for (i, (lbl, val, col)) in items.iter().enumerate() {
                        if i > 0 {
                            ui.label(RichText::new("│").color(BORDER));
                        }
                        ui.label(RichText::new(*lbl).monospace().size(10.0).color(TEXT_MUTED));
                        ui.label(RichText::new(val.to_string()).monospace().size(10.5).strong().color(*col));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(if is_live { "LIVE" } else { "STOPPED" })
                                .monospace()
                                .size(10.0)
                                .color(if is_live { TEXT_DIM } else { RED }),
                        );
                        draw_led(ui, if is_live { GREEN } else { RED }, 3.0);

                        if rec_status.active {
                            ui.label(RichText::new("│").color(BORDER));
                            ui.label(RichText::new("REC").monospace().size(10.0).color(RED));
                            draw_led(ui, RED, 3.0);
                        }

                        ui.label(RichText::new("│").color(BORDER));
                        ui.label(RichText::new(stats.total_packets.to_string()).monospace().size(10.5).strong().color(TEXT_DIM));
                        ui.label(RichText::new("PKTS").monospace().size(10.0).color(TEXT_MUTED));
                        ui.label(RichText::new("│").color(BORDER));
                        ui.label(
                            RichText::new(format!("{}/s", format_bytes(stats.bytes_per_sec)))
                                .monospace()
                                .size(10.5)
                                .color(CYAN),
                        );
                    });
                });
            });

        // ── 3. LEFT DEVICE SIDEBAR (Fixed-width painted cards) ───────────────
        egui::SidePanel::left("nv_sidebar")
            .exact_width(240.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::same(0.0)),
            )
            .show(ctx, |ui| {
                // Header strip (fixed 28px painted)
                let hdr_w = ui.available_width();
                let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(hdr_w, 28.0), Sense::hover());
                {
                    let p = ui.painter_at(hdr_rect);
                    p.text(
                        Pos2::new(hdr_rect.left() + 10.0, hdr_rect.center().y),
                        Align2::LEFT_CENTER,
                        "◈ DEVICES",
                        FontId::monospace(10.5),
                        TEXT_DIM,
                    );
                    p.text(
                        Pos2::new(hdr_rect.right() - 10.0, hdr_rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{} pkt/s", stats.packets_per_sec),
                        FontId::monospace(10.0),
                        TEXT_MUTED,
                    );
                    p.line_segment([hdr_rect.left_bottom(), hdr_rect.right_bottom()], Stroke::new(1.0_f32, BORDER));
                }

                // All Traffic card
                ui.add_space(6.0);
                let total_bytes = stats.upload_bytes + stats.download_bytes;
                let side_pad = 8.0;
                ui.horizontal(|ui| {
                    ui.add_space(side_pad);
                    let card_w = (hdr_w - side_pad * 2.0).max(120.0);
                    if draw_all_traffic_card(ui, card_w, self.selected_ip.is_none(), devices.len(), total_bytes).clicked() {
                        self.selected_ip = None;
                    }
                });

                ui.add_space(6.0);
                let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(hdr_w, 1.0), Sense::hover());
                ui.painter_at(sep_rect)
                    .line_segment([sep_rect.left_center(), sep_rect.right_center()], Stroke::new(1.0_f32, BORDER));

                // Scrollable device list
                egui::ScrollArea::vertical()
                    .id_salt("nv_device_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        let card_w = (ui.available_width() - side_pad * 2.0).max(120.0);
                        if devices.is_empty() {
                            ui.add_space(24.0);
                            ui.vertical_centered(|ui| {
                                ui.label(RichText::new("No devices detected.").monospace().size(11.0).color(TEXT_MUTED));
                                ui.label(RichText::new("Start capture to scan.").monospace().size(9.5).color(BORDER));
                            });
                        } else {
                            for dev in &devices {
                                let is_sel = self.selected_ip.as_deref() == Some(dev.ip.as_str());
                                ui.horizontal(|ui| {
                                    ui.add_space(side_pad);
                                    if draw_device_card(ui, card_w, dev, is_sel).clicked() {
                                        self.selected_ip = if is_sel { None } else { Some(dev.ip.clone()) };
                                    }
                                });
                                ui.add_space(5.0);
                            }
                        }
                        ui.add_space(6.0);
                    });
            });

        // ── 4. MAIN GROUPED TRAFFIC TABLE ────────────────────────────────────
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin::same(0.0)))
            .show(ctx, |ui| {
                // Filter grouped flows
                let q = self.search_query.to_ascii_lowercase();
                let rows: Vec<&DomainFlow> = flows
                    .iter()
                    .filter(|f| {
                        if let Some(ref ip) = self.selected_ip {
                            if f.device_ip != *ip && f.remote_ip != *ip {
                                return false;
                            }
                        }
                        if !q.is_empty() {
                            let ok = f.domain.to_ascii_lowercase().contains(&q)
                                || f.protocol.to_ascii_lowercase().contains(&q)
                                || f.device_ip.contains(&q)
                                || f.remote_ip.contains(&q)
                                || f.app.name.to_ascii_lowercase().contains(&q)
                                || f.info.to_ascii_lowercase().contains(&q);
                            if !ok {
                                return false;
                            }
                        }
                        true
                    })
                    .collect();

                // Sub-header bar
                egui::Frame::none()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(egui::Margin::symmetric(12.0, 5.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("◈ LIVE TRAFFIC").monospace().size(10.5).color(TEXT_DIM));
                            if let Some(ref ip) = self.selected_ip {
                                ui.label(RichText::new(format!("→ {}", ip)).monospace().size(10.5).strong().color(GREEN));
                                if cyber_btn(ui, "×", TEXT_DIM).on_hover_text("Clear device filter").clicked() {
                                    self.selected_ip = None;
                                }
                            }
                            ui.add_space(10.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .hint_text("filter domain / proto / ip...")
                                    .font(egui::TextStyle::Monospace)
                                    .desired_width(210.0),
                            );
                            if !self.search_query.is_empty() && cyber_btn(ui, "×", TEXT_DIM).clicked() {
                                self.search_query.clear();
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{} domains · grouped by IP", rows.len()))
                                        .monospace()
                                        .size(10.0)
                                        .color(TEXT_MUTED),
                                );
                            });
                        });
                    });

                // Error banner if capture failed
                if let Some(ref err) = status.last_error {
                    if status.mode == CaptureMode::Error {
                        egui::Frame::none()
                            .fill(Color32::from_rgb(35, 10, 16))
                            .stroke(Stroke::new(1.0_f32, RED))
                            .inner_margin(egui::Margin::symmetric(12.0, 7.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(format!("⚠ {}", err.message)).monospace().size(11.0).strong().color(RED));
                                        ui.label(RichText::new(&err.hint).monospace().size(10.0).color(AMBER));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if cyber_btn(ui, "↻ RETRY", GREEN).clicked() {
                                            retry_capture_req = true;
                                        }
                                    });
                                });
                            });
                    }
                }

                // Table body
                if rows.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(120.0);
                        ui.label(
                            RichText::new(if let Some(ref ip) = self.selected_ip {
                                format!("NO TRAFFIC FOR {}", ip)
                            } else {
                                "AWAITING PACKETS…".to_string()
                            })
                            .monospace()
                            .size(13.0)
                            .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Connect devices to your hotspot or generate network traffic")
                                .monospace()
                                .size(10.5)
                                .color(BORDER),
                        );
                    });
                } else {
                    // Responsive column layout based on available width
                    let total_w = ui.available_width().max(640.0);
                    let col_time = 12.0;
                    let col_domain = 84.0;
                    let domain_w = (total_w * 0.25).clamp(160.0, 300.0);
                    let col_proto = col_domain + domain_w;
                    let col_dev = col_proto + 66.0;
                    let col_rem = col_dev + 118.0;
                    let col_pkts = col_rem + 118.0;
                    let col_xfer = col_pkts + 54.0;
                    let col_info = col_xfer + 136.0;

                    // Header row
                    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), Sense::hover());
                    {
                        let p = ui.painter_at(hdr_rect);
                        p.rect_filled(hdr_rect, 0.0, BG_PANEL);
                        let cy = hdr_rect.center().y;
                        let x0 = hdr_rect.left();
                        let headers = [
                            (col_time, "TIME"),
                            (col_domain, "DOMAIN"),
                            (col_proto, "PROTO"),
                            (col_dev, "DEVICE IP"),
                            (col_rem, "REMOTE IP"),
                            (col_pkts, "PKTS"),
                            (col_xfer, "TRANSFER"),
                            (col_info, "PAYLOAD PREVIEW"),
                        ];
                        for (x, title) in headers {
                            if x < total_w - 20.0 {
                                p.text(Pos2::new(x0 + x, cy), Align2::LEFT_CENTER, title, FontId::monospace(10.0), TEXT_DIM);
                            }
                        }
                        p.line_segment([hdr_rect.left_bottom(), hdr_rect.right_bottom()], Stroke::new(1.0_f32, BORDER));
                    }

                    // Virtualized grouped rows
                    let row_h = 24.0;
                    egui::ScrollArea::vertical()
                        .id_salt("nv_traffic_scroll")
                        .auto_shrink([false, false])
                        .show_rows(ui, row_h, rows.len(), |ui, range| {
                            for i in range {
                                let flow = rows[i];
                                let w = ui.available_width().max(640.0);
                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
                                let p = ui.painter_at(rect);

                                if resp.hovered() {
                                    p.rect_filled(rect, 0.0, BG_CARD_SELECTED);
                                } else if i % 2 == 1 {
                                    p.rect_filled(rect, 0.0, BG_CARD.linear_multiply(0.45));
                                }

                                let cy = rect.center().y;
                                let x0 = rect.left();
                                let clip = |a: f32, b: f32| {
                                    let right = (x0 + b - 8.0).max(x0 + a + 1.0);
                                    p.with_clip_rect(Rect::from_min_max(Pos2::new(x0 + a, rect.top()), Pos2::new(right, rect.bottom())))
                                };

                                // 1. Last seen time
                                clip(col_time, col_domain).text(
                                    Pos2::new(x0 + col_time, cy),
                                    Align2::LEFT_CENTER,
                                    fmt_time(flow.last_seen_ms),
                                    FontId::monospace(10.5),
                                    TEXT_DIM,
                                );

                                // 2. Domain
                                let domain_col = if flow.domain.parse::<std::net::IpAddr>().is_ok() {
                                    TEXT_DIM
                                } else {
                                    TEXT
                                };
                                clip(col_domain, col_proto).text(
                                    Pos2::new(x0 + col_domain, cy),
                                    Align2::LEFT_CENTER,
                                    &flow.domain,
                                    FontId::monospace(11.0),
                                    domain_col,
                                );

                                // 3. Protocol badge
                                let (fg, bg, brd) = proto_badge_colors(&flow.protocol);
                                let badge = Rect::from_min_size(Pos2::new(x0 + col_proto, cy - 8.0), Vec2::new(52.0, 16.0));
                                p.rect(badge, Rounding::same(2.0), bg, Stroke::new(1.0_f32, brd));
                                p.with_clip_rect(badge).text(
                                    badge.center(),
                                    Align2::CENTER_CENTER,
                                    &flow.protocol,
                                    FontId::monospace(9.5),
                                    fg,
                                );

                                // 4. Device IP
                                clip(col_dev, col_rem).text(
                                    Pos2::new(x0 + col_dev, cy),
                                    Align2::LEFT_CENTER,
                                    &flow.device_ip,
                                    FontId::monospace(10.5),
                                    CYAN,
                                );

                                // 5. Remote IP
                                clip(col_rem, col_pkts).text(
                                    Pos2::new(x0 + col_rem, cy),
                                    Align2::LEFT_CENTER,
                                    &flow.remote_ip,
                                    FontId::monospace(10.5),
                                    TEXT_MUTED,
                                );

                                // 6. Packet count
                                clip(col_pkts, col_xfer).text(
                                    Pos2::new(x0 + col_pkts, cy),
                                    Align2::LEFT_CENTER,
                                    format!("×{}", flow.packet_count),
                                    FontId::monospace(10.0),
                                    TEXT_DIM,
                                );

                                // 7. Cumulative transfer (↑ / ↓)
                                let xfer_txt = format!(
                                    "↑{} ↓{}",
                                    format_bytes(flow.upload_bytes),
                                    format_bytes(flow.download_bytes)
                                );
                                let xfer_col = if flow.upload_bytes > flow.download_bytes {
                                    AMBER
                                } else {
                                    GREEN_DIM
                                };
                                clip(col_xfer, col_info).text(
                                    Pos2::new(x0 + col_xfer, cy),
                                    Align2::LEFT_CENTER,
                                    xfer_txt,
                                    FontId::monospace(10.0),
                                    xfer_col,
                                );

                                // 8. Payload preview
                                if col_info < w - 16.0 {
                                    clip(col_info, w + 4.0).text(
                                        Pos2::new(x0 + col_info, cy),
                                        Align2::LEFT_CENTER,
                                        format!("▸ {}", flow.info),
                                        FontId::monospace(10.0),
                                        TEXT_DIM,
                                    );
                                }

                                if resp.clicked() {
                                    self.inspected_flow = Some(flow.clone());
                                }
                            }
                        });
                }
            });

        // ── Flow Inspector Modal ─────────────────────────────────────────────
        if let Some(snapshot) = self.inspected_flow.clone() {
            let flow = flows
                .iter()
                .find(|f| f.device_ip == snapshot.device_ip && f.domain.eq_ignore_ascii_case(&snapshot.domain))
                .cloned()
                .unwrap_or(snapshot);
            if !draw_flow_inspector(ctx, &flow) {
                self.inspected_flow = None;
            }
        }

        // ── Debug Diagnostics Modal ──────────────────────────────────────────
        if self.show_debug_modal {
            let mut open = true;
            egui::Window::new("◈ CAPTURE DEBUG CONSOLE")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(540.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("ENGINE:").monospace().size(10.5).color(TEXT_DIM));
                        ui.label(RichText::new(&status.engine).monospace().size(11.0).color(GREEN));
                        ui.label(RichText::new("│").color(BORDER));
                        ui.label(RichText::new(format!("PKTS: {}", status.packets_captured)).monospace().size(11.0).color(CYAN));
                    });

                    if let Some(ref err) = status.last_error {
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(RichText::new(format!("ERROR: {}", err.message)).monospace().size(11.0).color(RED)).wrap());
                        ui.add(egui::Label::new(RichText::new(format!("HINT:  {}", err.hint)).monospace().size(10.5).color(AMBER)).wrap());
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if cyber_btn(ui, "↻ RETRY CAPTURE", GREEN).clicked() {
                            retry_capture_req = true;
                        }
                        if cyber_btn(ui, "CLEAR LOGS", AMBER).clicked() {
                            clear_logs_req = true;
                        }
                    });
                    ui.separator();

                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for entry in &debug_logs {
                            let col = match entry.level.as_str() {
                                "ERROR" => RED,
                                "WARN" => AMBER,
                                _ => CYAN,
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("[{}]", entry.level)).monospace().size(10.0).color(col));
                                ui.label(RichText::new(&entry.message).monospace().size(10.5).color(TEXT));
                            });
                            if let Some(ref det) = entry.details {
                                ui.add(egui::Label::new(RichText::new(det).monospace().size(9.5).color(TEXT_DIM)).wrap());
                            }
                        }
                    });
                });
            if !open {
                self.show_debug_modal = false;
            }
        }

        // ── Execute Actions ──────────────────────────────────────────────────
        if let Some(iface) = switch_iface_req {
            self.controller.switch_interface(&iface);
        }
        if let Some(start) = toggle_capture_req {
            if start {
                self.controller.start();
            } else {
                self.controller.stop();
            }
        }
        if retry_capture_req {
            self.controller.start();
        }
        if let Some(fmt) = start_rec_req {
            let mut s = self.state.lock().unwrap();
            if let Err(e) = s.recorder.start(&fmt) {
                s.push_log("ERROR", e, None);
            }
        }
        if stop_rec_req {
            self.state.lock().unwrap().recorder.stop();
        }
        if clear_stats_req {
            self.state.lock().unwrap().clear_stats();
            self.inspected_flow = None;
        }
        if clear_logs_req {
            self.state.lock().unwrap().debug_logs.clear();
        }
    }
}
