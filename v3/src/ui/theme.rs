use eframe::egui::{self, Color32, Rounding, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(5, 10, 14); // #050a0e
pub const BG_PANEL: Color32 = Color32::from_rgb(7, 13, 18); // #070d12
pub const BG_CARD: Color32 = Color32::from_rgb(11, 24, 32); // #0b1820
pub const BG_CARD_SELECTED: Color32 = Color32::from_rgb(14, 42, 24); // #0e2a18
pub const BORDER: Color32 = Color32::from_rgb(13, 34, 24); // #0d2218
pub const GREEN: Color32 = Color32::from_rgb(0, 255, 136); // #00ff88
pub const GREEN_DIM: Color32 = Color32::from_rgb(0, 204, 102); // #00cc66
pub const TEXT: Color32 = Color32::from_rgb(160, 255, 184); // #a0ffb8
pub const TEXT_DIM: Color32 = Color32::from_rgb(61, 122, 82); // #3d7a52
pub const TEXT_MUTED: Color32 = Color32::from_rgb(26, 56, 40); // #1a3828
pub const CYAN: Color32 = Color32::from_rgb(0, 229, 255); // #00e5ff
pub const AMBER: Color32 = Color32::from_rgb(255, 179, 0); // #ffb300
pub const RED: Color32 = Color32::from_rgb(255, 59, 92); // #ff3b5c
pub const PURPLE: Color32 = Color32::from_rgb(187, 136, 255); // #bb88ff
pub const TEAL: Color32 = Color32::from_rgb(0, 221, 204); // #00ddcc
pub const PINK: Color32 = Color32::from_rgb(255, 136, 204); // #ff88cc
pub const ORANGE: Color32 = Color32::from_rgb(255, 136, 68); // #ff8844
pub const LIME: Color32 = Color32::from_rgb(170, 255, 68); // #aaff44

pub fn apply_v1_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(10, 21, 32); // #0a1520
    visuals.faint_bg_color = Color32::from_rgb(8, 18, 24);
    visuals.window_rounding = Rounding::same(3.0);
    visuals.window_stroke = Stroke::new(1.0_f32, GREEN_DIM);
    visuals.override_text_color = Some(TEXT);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.noninteractive.rounding = Rounding::same(2.0);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(10, 21, 32);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, GREEN);
    visuals.widgets.inactive.rounding = Rounding::same(2.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(14, 32, 24);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GREEN_DIM);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, GREEN);
    visuals.widgets.hovered.rounding = Rounding::same(2.0);

    visuals.widgets.active.bg_fill = BG_CARD_SELECTED;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, GREEN);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, GREEN);
    visuals.widgets.active.rounding = Rounding::same(2.0);

    visuals.selection.bg_fill = Color32::from_rgb(14, 48, 28);
    visuals.selection.stroke = Stroke::new(1.0_f32, GREEN);

    ctx.set_visuals(visuals);
}

pub fn format_bytes(b: u64) -> String {
    if b == 0 {
        return "0 B".to_string();
    }
    if b < 1024 {
        return format!("{} B", b);
    }
    if b < 1_048_576 {
        return format!("{:.1} KB", b as f64 / 1024.0);
    }
    format!("{:.2} MB", b as f64 / 1_048_576.0)
}

/// Returns (fg_color, bg_color, border_color) matching V1's exact protocol badges
pub fn proto_badge_colors(proto: &str) -> (Color32, Color32, Color32) {
    match proto {
        "DNS" => (CYAN, Color32::from_rgb(0, 26, 51), Color32::from_rgb(0, 51, 102)),
        "TLS" => (AMBER, Color32::from_rgb(26, 16, 0), Color32::from_rgb(51, 34, 0)),
        "HTTP" | "HTTP2" => (PURPLE, Color32::from_rgb(13, 0, 26), Color32::from_rgb(34, 0, 51)),
        "TCP" => (GREEN, Color32::from_rgb(0, 26, 13), Color32::from_rgb(0, 51, 34)),
        "UDP" => (TEAL, Color32::from_rgb(0, 26, 26), Color32::from_rgb(0, 51, 51)),
        "QUIC" => (PINK, Color32::from_rgb(26, 0, 13), Color32::from_rgb(51, 0, 34)),
        "DHCP" => (LIME, Color32::from_rgb(13, 26, 0), Color32::from_rgb(34, 51, 0)),
        "ICMP" | "ICMPv6" => (ORANGE, Color32::from_rgb(26, 10, 0), Color32::from_rgb(51, 21, 0)),
        _ => (ORANGE, Color32::from_rgb(26, 10, 0), Color32::from_rgb(51, 21, 0)),
    }
}
