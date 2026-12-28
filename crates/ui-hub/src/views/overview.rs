//! Overview view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::{Color32, RichText};

impl PargetHubApp {
    pub(crate) fn view_overview(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let accent2 = self.accent2();
        ui.label(
            RichText::new(self.localizer.t("app-tagline"))
                .size(14.0)
                .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            metric_card(
                ui,
                "CPU Load",
                &format!("{:.0}%", self.measures.sensors.cpu_total_percent),
                &format!("{} cores", self.measures.sensors.cpu_per_core.len()),
                accent,
            );
            metric_card(
                ui,
                "Memory",
                &format!("{:.0}%", self.measures.sensors.memory_percent),
                &data_engine::format_bytes(self.measures.sensors.memory_used_bytes),
                accent2,
            );
            metric_card(
                ui,
                "Uptime",
                &data_engine::format_uptime(self.measures.sensors.uptime_secs),
                &self.measures.sensors.hostname,
                Color32::from_rgb(52, 211, 153),
            );
            metric_card(
                ui,
                "Network",
                &format!(
                    "↓{}/s",
                    data_engine::format_bytes(self.measures.sensors.net_rx_bytes_per_sec)
                ),
                &format!(
                    "↑{}/s",
                    data_engine::format_bytes(self.measures.sensors.net_tx_bytes_per_sec)
                ),
                Color32::from_rgb(244, 114, 182),
            );
        });

        ui.add_space(12.0);
        ui.heading("Quick Suite Toggles");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.config.island.enabled, "Live Island");
            ui.checkbox(&mut self.config.dock.enabled, "Glass Dock / Bar");
            ui.checkbox(&mut self.config.start_menu.enabled, "Custom Start Menu");
            ui.checkbox(&mut self.config.power_flyout.enabled, "Power Flyout");
            ui.checkbox(
                &mut self.config.indicator_flyouts.enabled,
                "Indicator Flyouts",
            );
            ui.checkbox(&mut self.config.widgets.enabled, "Desktop Widgets");
            ui.checkbox(&mut self.config.wallpaper.enabled, "Live Wallpaper");
            ui.checkbox(&mut self.config.window_tiling.enabled, "Window Snapping");
            ui.checkbox(
                &mut self.config.command_palette_enabled,
                "Command Palette (Alt+Space)",
            );
        });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("⏻ Power Flyout (Alt+Q)").clicked() {
                self.power_flyout.show(&self.config.power_flyout);
            }
            if ui.button("⊞ Start Menu (Ctrl+Shift+Space)").clicked() {
                self.start_menu.open = !self.start_menu.open;
            }
            if ui.button("Ambient Scenes").clicked() {
                self.tab = crate::app::NavTab::Scenes;
            }
            if ui.button("Activity & Windows").clicked() {
                self.tab = crate::app::NavTab::Activity;
            }
            if ui.button("System Fonts").clicked() {
                self.tab = crate::app::NavTab::Fonts;
            }
            if ui.button("Night Light").clicked() {
                let _ = win_bridge::shell_open("ms-settings:nightlight");
                self.status_toast = Some("Opened Night Light settings.".to_string());
            }
            if ui.button("Toggle Desktop Icons").clicked() {
                let cur = win_bridge::are_desktop_icons_visible();
                let next = !cur;
                let _ = win_bridge::set_desktop_icons_visible(next);
                self.config.dock.hide_desktop_icons = !next;
                self.status_toast = Some(if next {
                    "Desktop icons shown.".to_string()
                } else {
                    "Desktop icons hidden.".to_string()
                });
            }
            if ui.button("Next Wallpaper (Ctrl+Alt+N)").clicked()
                && let Some(next_id) = self.playlist_player.next(&self.config.wallpaper.playlist)
            {
                self.active_shader_preset = next_id.clone();
                self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                self.monitor_wallpapers.set_shader(None, &next_id);
                self.status_toast = Some(format!("Switched wallpaper to '{next_id}'"));
            }
        });

        ui.add_space(12.0);
        card_frame(ui, |ui| {
            ui.heading("Active Backend & Guardrails");
            ui.label(format!("Renderer backend: {:?}", self.backend));
            ui.label(format!(
                "Stock taskbar hidden: {}",
                win_bridge::is_taskbar_hidden()
            ));
            ui.label(format!(
                "Desktop icons visible: {}",
                win_bridge::are_desktop_icons_visible()
            ));
            ui.label("Unsafe isolation: strictly inside crates/win-bridge (all other crates #![forbid(unsafe_code)])");
            ui.label("Zero WebView · Zero Electron · Zero DLL injection");
        });
    }
}
