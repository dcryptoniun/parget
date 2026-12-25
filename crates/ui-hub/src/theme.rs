//! Design tokens and `egui` theme styling matching Parget's Obsidian Sky aesthetic.

use egui::{Color32, CornerRadius, Stroke, Style, Visuals};
use parget_core::ThemeConfig;

/// Parses a `#RRGGBB` hex string into an `egui::Color32`.
#[must_use]
pub fn hex_color(hex: &str, fallback: Color32) -> Color32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&clean[0..2], 16) else {
        return fallback;
    };
    let Ok(g) = u8::from_str_radix(&clean[2..4], 16) else {
        return fallback;
    };
    let Ok(b) = u8::from_str_radix(&clean[4..6], 16) else {
        return fallback;
    };
    Color32::from_rgb(r, g, b)
}

/// Applies Parget's native design tokens to an `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, theme: &ThemeConfig, high_contrast: bool) {
    let bg = if high_contrast {
        Color32::BLACK
    } else {
        hex_color(&theme.bg_hex, Color32::from_rgb(11, 14, 23))
    };
    let surface = if high_contrast {
        Color32::from_rgb(18, 18, 22)
    } else {
        hex_color(&theme.surface_hex, Color32::from_rgb(30, 38, 59))
    };
    let accent = hex_color(&theme.accent_hex, Color32::from_rgb(56, 189, 248));
    let text = hex_color(&theme.text_hex, Color32::from_rgb(226, 232, 240));
    let border = if high_contrast {
        Color32::WHITE
    } else {
        Color32::from_rgb(51, 65, 85)
    };
    let r = theme.corner_radius.clamp(2.0, 24.0).round() as u8;

    let mut visuals = Visuals::dark();
    visuals.panel_fill = bg;
    visuals.window_fill = surface;
    visuals.extreme_bg_color = Color32::from_rgb(8, 10, 18);
    visuals.faint_bg_color = Color32::from_rgb(20, 24, 36);
    visuals.selection.bg_fill = accent.gamma_multiply(0.32);
    visuals.selection.stroke = Stroke::new(1.5, accent);
    visuals.override_text_color = Some(text);
    visuals.window_corner_radius = CornerRadius::same(r);
    visuals.widgets.noninteractive.bg_fill = surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(r.min(12));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 31, 48);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(r.min(10));
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(36, 46, 70);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2, accent);
    visuals.widgets.active.bg_fill = accent.gamma_multiply(0.35);

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    ctx.set_style_of(egui::Theme::Dark, style);
}
