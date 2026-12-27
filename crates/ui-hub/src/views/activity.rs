//! Activity Monitor, Open Windows Switcher, and zero-injection Window Snapping/Tiling view.

use crate::app::PargetHubApp;
use crate::components::{badge_pill, card_frame, metric_card};
use egui::{Color32, RichText};
use win_bridge::WindowSnapPosition;

impl PargetHubApp {
    pub(crate) fn view_activity(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let accent2 = self.accent2();

        // Live telemetry cards incl. network RX/TX speeds
        ui.horizontal_wrapped(|ui| {
            metric_card(
                ui,
                "CPU Usage",
                &format!("{:.1}%", self.measures.sensors.cpu_total_percent),
                &format!("{} logical cores", self.measures.sensors.cpu_per_core.len()),
                accent,
            );
            metric_card(
                ui,
                "Memory",
                &format!("{:.1}%", self.measures.sensors.memory_percent),
                &format!(
                    "{} / {}",
                    data_engine::format_bytes(self.measures.sensors.memory_used_bytes),
                    data_engine::format_bytes(self.measures.sensors.memory_total_bytes)
                ),
                accent2,
            );
            metric_card(
                ui,
                "Download",
                &format!(
                    "{}/s",
                    data_engine::format_bytes(self.measures.sensors.net_rx_bytes_per_sec)
                ),
                "Live RX",
                Color32::from_rgb(52, 211, 153),
            );
            metric_card(
                ui,
                "Upload",
                &format!(
                    "{}/s",
                    data_engine::format_bytes(self.measures.sensors.net_tx_bytes_per_sec)
                ),
                "Live TX",
                Color32::from_rgb(244, 114, 182),
            );
        });
        ui.add_space(10.0);

        ui.horizontal_top(|ui| {
            // Window Tiling / Snapping controls
            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.heading("Window Snapping & Tiling");
                let wt = &mut self.config.window_tiling;
                ui.checkbox(&mut wt.enabled, "Enable Snap Hotkeys");
                ui.add(egui::Slider::new(&mut wt.gap_px, 0..=48).text("Inner Gap (px)"));
                ui.add(
                    egui::Slider::new(&mut wt.outer_margin_px, 0..=64).text("Outer Margin (px)"),
                );
                ui.label(
                    RichText::new(
                        "Ctrl+Alt+Arrows snap halves  ·  Ctrl+Alt+Enter fill  ·  Ctrl+Alt+C center",
                    )
                    .size(11.0)
                    .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.separator();
                let gap = wt.gap_px;
                let margin = wt.outer_margin_px;
                let snap_buttons = [
                    ("Left Half", WindowSnapPosition::LeftHalf),
                    ("Right Half", WindowSnapPosition::RightHalf),
                    ("Top Half", WindowSnapPosition::TopHalf),
                    ("Bottom Half", WindowSnapPosition::BottomHalf),
                    ("Top-Left", WindowSnapPosition::TopLeftQuarter),
                    ("Top-Right", WindowSnapPosition::TopRightQuarter),
                    ("Bottom-Left", WindowSnapPosition::BottomLeftQuarter),
                    ("Bottom-Right", WindowSnapPosition::BottomRightQuarter),
                    ("Fill", WindowSnapPosition::Maximize),
                    ("Center", WindowSnapPosition::Center),
                ];
                for chunk in snap_buttons.chunks(4) {
                    ui.horizontal(|ui| {
                        for (label, pos) in chunk {
                            if ui.button(*label).clicked() {
                                match win_bridge::snap_foreground_window(*pos, gap, margin) {
                                    Ok(r) => {
                                        self.status_toast = Some(format!(
                                            "Snapped {label} -> {}x{} at ({}, {})",
                                            r.width, r.height, r.x, r.y
                                        ));
                                    }
                                    Err(e) => {
                                        self.status_toast = Some(format!("Snap error: {e}"));
                                    }
                                }
                            }
                        }
                    });
                }
            });

            // Open Windows Switcher (zero injection via EnumWindows)
            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.horizontal(|ui| {
                    ui.heading("Open Windows");
                    if ui.small_button("↻ Refresh").clicked() {
                        self.open_windows = win_bridge::list_open_windows().unwrap_or_default();
                    }
                });
                if self.open_windows.is_empty() {
                    self.open_windows = win_bridge::list_open_windows().unwrap_or_default();
                }
                let mut focus_req = None;
                let mut close_req = None;
                for win in &self.open_windows {
                    ui.horizontal(|ui| {
                        badge_pill(ui, &format!("PID {}", win.process_id), accent2);
                        if ui.button(&win.title).clicked() {
                            focus_req = Some(win.hwnd);
                        }
                        if ui.small_button("✕").clicked() {
                            close_req = Some(win.hwnd);
                        }
                    });
                }
                if let Some(hwnd) = focus_req {
                    let _ = win_bridge::focus_window(hwnd);
                    self.status_toast = Some(format!("Focused window HWND {hwnd}"));
                }
                if let Some(hwnd) = close_req {
                    let _ = win_bridge::close_window(hwnd);
                    self.open_windows.retain(|w| w.hwnd != hwnd);
                    self.status_toast = Some(format!("Sent WM_CLOSE to HWND {hwnd}"));
                }
            });
        });

        ui.add_space(10.0);

        // Top Processes Activity Monitor
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Top Processes (Activity Monitor)");
                if ui.small_button("↻ Refresh").clicked() {
                    self.top_processes = self.sensors.top_processes(12);
                }
            });
            if self.top_processes.is_empty() {
                self.top_processes = self.sensors.top_processes(12);
            }
            egui::Grid::new("parget_proc_grid")
                .striped(true)
                .spacing([20.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("PID").strong().color(accent));
                    ui.label(RichText::new("Process").strong().color(accent));
                    ui.label(RichText::new("CPU %").strong().color(accent));
                    ui.label(RichText::new("Memory").strong().color(accent));
                    ui.end_row();
                    for proc in &self.top_processes {
                        ui.label(proc.pid.to_string());
                        ui.label(&proc.name);
                        ui.label(format!("{:.1}%", proc.cpu_percent));
                        ui.label(data_engine::format_bytes(proc.memory_bytes));
                        ui.end_row();
                    }
                });
        });
    }
}
