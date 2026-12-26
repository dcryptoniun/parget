//! Shared native UI components and demo plugin helpers for Parget Control Hub.

use crate::theme::hex_color;
use data_engine::{MeasureRegistry, SensorCollector};
use egui::{Color32, CornerRadius, Frame, Pos2, RichText, Stroke, Vec2};
use module_widgets::{MeterKind, WidgetInstance};
use parget_core::{Capability, LEAD_DEVELOPER, PackageKind, PackageManifest, STUDIO_NAME};
use plugin_host::{
    CapabilityGrantSet, LoadedPlugin, PluginHost, PluginOutput, PluginRuntime, UiNode,
};

pub(crate) fn card_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::group(ui.style())
        .fill(Color32::from_rgb(20, 26, 42))
        .stroke(Stroke::new(1.0, Color32::from_rgb(43, 55, 78)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(12.0)
        .show(ui, add_contents);
}

pub(crate) fn badge_pill(ui: &mut egui::Ui, label: &str, color: Color32) {
    Frame::NONE
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.0).color(color));
        });
}

pub(crate) fn metric_card(ui: &mut egui::Ui, title: &str, value: &str, sub: &str, color: Color32) {
    Frame::NONE
        .fill(Color32::from_rgb(22, 29, 46))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_width(148.0);
            ui.label(
                RichText::new(title)
                    .size(11.5)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.label(RichText::new(value).size(20.0).strong().color(color));
            ui.label(
                RichText::new(sub)
                    .size(11.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
        });
}

pub(crate) fn draw_widget_meters(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    widget: &WidgetInstance,
    measures: &MeasureRegistry,
    sensors: &SensorCollector,
    accent: Color32,
) {
    let mut y = rect.min.y + 36.0;
    for meter in &widget.meters {
        match meter {
            MeterKind::Text {
                prefix,
                measure,
                font_size,
            } => {
                let val = measures.evaluate(measure);
                ui.painter().text(
                    Pos2::new(rect.min.x + 12.0, y),
                    egui::Align2::LEFT_TOP,
                    format!("{prefix}{}", val.formatted),
                    egui::FontId::proportional((*font_size).min(28.0)),
                    Color32::WHITE,
                );
                y += font_size.min(28.0) + 6.0;
            }
            MeterKind::ArcGauge {
                label,
                measure,
                accent_hex,
            } => {
                let val = measures.evaluate(measure);
                let col = hex_color(accent_hex, accent);
                let frac = (val.numeric / 100.0).clamp(0.0, 1.0) as f32;
                let radius = 16.0_f32;
                let center = Pos2::new(rect.min.x + 28.0, y + 18.0);
                // Background ring track.
                ui.painter().circle_stroke(
                    center,
                    radius,
                    Stroke::new(3.5, Color32::from_rgb(16, 22, 36)),
                );
                // Active arc polyline (24 segments from -90 deg clockwise).
                let segs = 24usize;
                let active_segs = ((segs as f32 * frac).round() as usize).max(1);
                let mut pts = Vec::with_capacity(active_segs + 1);
                for i in 0..=active_segs {
                    let a = -std::f32::consts::FRAC_PI_2
                        + (i as f32 / segs as f32) * std::f32::consts::TAU;
                    pts.push(Pos2::new(
                        center.x + a.cos() * radius,
                        center.y + a.sin() * radius,
                    ));
                }
                ui.painter()
                    .add(egui::Shape::line(pts, Stroke::new(3.5, col)));
                ui.painter().text(
                    Pos2::new(rect.min.x + 56.0, y + 11.0),
                    egui::Align2::LEFT_TOP,
                    format!("{label}: {}", val.formatted),
                    egui::FontId::proportional(12.5),
                    Color32::from_rgb(226, 232, 240),
                );
                y += 42.0;
            }
            MeterKind::BarGraph {
                label,
                measure,
                accent_hex,
            } => {
                let val = measures.evaluate(measure);
                let col = hex_color(accent_hex, accent);
                let bar_w = (rect.width() - 24.0).max(20.0);
                let frac = (val.numeric / 100.0).clamp(0.0, 1.0) as f32;
                ui.painter().text(
                    Pos2::new(rect.min.x + 12.0, y),
                    egui::Align2::LEFT_TOP,
                    format!("{label}: {}", val.formatted),
                    egui::FontId::proportional(11.5),
                    Color32::from_rgb(203, 213, 225),
                );
                let bar_rect = egui::Rect::from_min_size(
                    Pos2::new(rect.min.x + 12.0, y + 16.0),
                    Vec2::new(bar_w, 8.0),
                );
                ui.painter().rect_filled(
                    bar_rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(12, 16, 28),
                );
                let fill_rect =
                    egui::Rect::from_min_size(bar_rect.min, Vec2::new(bar_w * frac, 8.0));
                ui.painter()
                    .rect_filled(fill_rect, CornerRadius::same(4), col);
                y += 34.0;
            }
            MeterKind::Histogram { series, accent_hex } => {
                let col = hex_color(accent_hex, accent);
                let samples = if series == "mem" {
                    sensors.mem_history()
                } else {
                    sensors.cpu_history()
                };
                let hist_w = (rect.width() - 24.0).max(32.0);
                let hist_h = (rect.max.y - y - 10.0).clamp(18.0, 48.0);
                let hist_rect = egui::Rect::from_min_size(
                    Pos2::new(rect.min.x + 12.0, y),
                    Vec2::new(hist_w, hist_h),
                );
                ui.painter().rect_filled(
                    hist_rect,
                    CornerRadius::same(6),
                    Color32::from_rgb(12, 16, 28),
                );
                if samples.len() >= 2 {
                    let pts: Vec<Pos2> = samples
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let fx = i as f32 / (samples.len() - 1) as f32;
                            let fy = 1.0 - (v / 100.0).clamp(0.0, 1.0);
                            Pos2::new(hist_rect.min.x + fx * hist_w, hist_rect.min.y + fy * hist_h)
                        })
                        .collect();
                    ui.painter()
                        .add(egui::Shape::line(pts, Stroke::new(1.8, col)));
                }
                y += hist_h + 8.0;
            }
            MeterKind::AudioBars {
                band_count,
                accent_hex,
            } => {
                let col = hex_color(accent_hex, accent);
                if let Some(ref spec) = measures.spectrum {
                    let count = (*band_count).min(spec.bands.len()).max(1);
                    let bw = ((rect.width() - 24.0) / count as f32).max(2.0);
                    let max_h = (rect.max.y - y - 10.0).max(16.0);
                    for (i, amp) in spec.bands.iter().take(count).enumerate() {
                        let bh = (amp * max_h).max(3.0);
                        let br = egui::Rect::from_min_size(
                            Pos2::new(rect.min.x + 12.0 + i as f32 * bw, y + max_h - bh),
                            Vec2::new((bw - 2.0).max(1.5), bh),
                        );
                        ui.painter().rect_filled(br, CornerRadius::same(2), col);
                    }
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn render_ui_node(ui: &mut egui::Ui, node: &UiNode, accent: Color32) -> Option<String> {
    match node {
        UiNode::Column { children, .. } => {
            let mut clicked = None;
            for child in children {
                if let Some(act) = render_ui_node(ui, child, accent) {
                    clicked = Some(act);
                }
            }
            clicked
        }
        UiNode::Row { children, .. } => {
            let mut clicked = None;
            ui.horizontal(|ui| {
                for child in children {
                    if let Some(act) = render_ui_node(ui, child, accent) {
                        clicked = Some(act);
                    }
                }
            });
            clicked
        }
        UiNode::Text { value, .. } => {
            ui.label(value);
            None
        }
        UiNode::Badge { label, color_hex } => {
            badge_pill(ui, label, hex_color(color_hex, accent));
            None
        }
        UiNode::Progress {
            label,
            value,
            color_hex,
        } => {
            let col = hex_color(color_hex, accent);
            ui.add(
                egui::ProgressBar::new(value.clamp(0.0, 1.0))
                    .text(label)
                    .fill(col),
            );
            None
        }
        UiNode::Button { label, action } => ui.button(label).clicked().then(|| action.clone()),
        UiNode::Divider => {
            ui.separator();
            None
        }
    }
}

pub(crate) fn register_builtin_demo_plugins(host: &mut PluginHost) {
    let rhai_src = r##"
if action_name() == "toggle_focus" {
    if state_get("focus") == "on" {
        state_set("focus", "off");
    } else {
        state_set("focus", "on");
    }
}
let focus = state_get("focus");
let cpu = get_cpu();
let ram = get_ram();
ui_badge(if focus == "on" { "Deep Focus ON" } else { "Rhai Sandbox" }, "#38BDF8");
ui_progress("CPU", cpu / 100.0, "#38BDF8");
ui_progress("RAM", ram / 100.0, "#818CF8");
ui_divider();
ui_button(if focus == "on" { "End Focus Session" } else { "Start Focus Session" }, "toggle_focus");
"##;
    host.register(LoadedPlugin {
        manifest: PackageManifest {
            kind: PackageKind::Plug,
            id: "core.focus-companion".to_string(),
            name: "Focus Companion".to_string(),
            version: "1.0.0".to_string(),
            author: LEAD_DEVELOPER.to_string(),
            description: "Built-in Rhai plugin".to_string(),
            license: "MIT".to_string(),
            entry: "plugin.rhai".to_string(),
            preview: None,
            min_parget_version: None,
            capabilities: vec![Capability::ReadSensors],
            settings: vec![],
            tags: vec![],
        },
        runtime: PluginRuntime::Rhai,
        payload: rhai_src.as_bytes().to_vec(),
        grants: CapabilityGrantSet::from_iter([Capability::ReadSensors]),
        enabled: true,
    });

    let wat_src = r#"
(module
  (func (export "parget_api_version") (result i32) (i32.const 1))
  (func (export "parget_render_metric") (param i32) (result i32)
    (local.get 0))
)
"#;
    host.register(LoadedPlugin {
        manifest: PackageManifest {
            kind: PackageKind::Plug,
            id: "core.wasm-meter".to_string(),
            name: "WASM CPU Meter".to_string(),
            version: "1.0.0".to_string(),
            author: STUDIO_NAME.to_string(),
            description: "Built-in fuel-metered WASM plugin".to_string(),
            license: "MIT".to_string(),
            entry: "plugin.wat".to_string(),
            preview: None,
            min_parget_version: None,
            capabilities: vec![Capability::ReadSensors],
            settings: vec![],
            tags: vec![],
        },
        runtime: PluginRuntime::Wasm,
        payload: wat_src.as_bytes().to_vec(),
        grants: CapabilityGrantSet::from_iter([Capability::ReadSensors]),
        enabled: true,
    });
}

pub(crate) fn run_all_plugins(
    host: &PluginHost,
    sensors: &data_engine::SensorSnapshot,
    fft_peak: f32,
) -> Vec<PluginOutput> {
    host.list()
        .iter()
        .filter_map(|p| host.execute(&p.manifest.id, sensors, fft_peak).ok())
        .collect()
}
