//! Diagnostics view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use parget_core::UpdateChannel;

impl PargetHubApp {
    pub(crate) fn view_diagnostics(&mut self, ui: &mut egui::Ui) {
        let stats = self.pacer.stats();
        card_frame(ui, |ui| {
            ui.heading("Frame Pacer & Performance");
            ui.label(format!("Render state: {:?}", self.pacer.state()));
            ui.label(format!(
                "Avg frame ms: {:.2}  |  p99: {:.2}  |  Dropped: {}",
                stats.avg_frame_ms, stats.p99_frame_ms, stats.dropped_frames
            ));
            ui.label(format!("Backend: {:?}", self.backend));
            ui.label(format!(
                "OS: {}  |  Host: {}",
                self.measures.sensors.os_name, self.measures.sensors.hostname
            ));
        });
        ui.add_space(8.0);
        card_frame(ui, |ui| {
            ui.heading("Updates (Ed25519 + SHA-256 Runtime Verification)");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.config.update_channel,
                    UpdateChannel::Stable,
                    "Stable",
                );
                ui.selectable_value(
                    &mut self.config.update_channel,
                    UpdateChannel::Nightly,
                    "Nightly",
                );
            });
            ui.label(self.localizer.t("updater-up-to-date"));
            ui.label("CI code-signing and Winget automation are intentionally omitted.");
        });
    }
}
