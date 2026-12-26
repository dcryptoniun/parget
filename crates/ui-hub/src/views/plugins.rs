//! Plugins view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::RichText;

impl PargetHubApp {
    pub(crate) fn view_plugins(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sandboxed Plugin Host (.pgplug — wasmi WASM & Rhai)");
        if ui.button("Re-run Sandbox Plugins").clicked() {
            let peak = self.measures.spectrum.as_ref().map_or(0.0, |s| s.peak);
            self.plugin_outputs = run_all_plugins(&self.plugin_host, &self.measures.sensors, peak);
        }
        ui.add_space(6.0);
        let mut dispatched: Option<(String, String)> = None;
        for out in &self.plugin_outputs {
            card_frame(ui, |ui| {
                ui.label(RichText::new(&out.plugin_id).strong());
                if let Some(action) = render_ui_node(ui, &out.ui, self.accent()) {
                    dispatched = Some((out.plugin_id.clone(), action));
                }
            });
            ui.add_space(6.0);
        }
        if let Some((pid, action)) = dispatched {
            let peak = self.measures.spectrum.as_ref().map_or(0.0, |s| s.peak);
            match self.plugin_host.execute_with_action(
                &pid,
                &self.measures.sensors,
                peak,
                Some(&action),
            ) {
                Ok(updated) => {
                    if let Some(slot) = self.plugin_outputs.iter_mut().find(|o| o.plugin_id == pid)
                    {
                        *slot = updated;
                    }
                    self.status_toast = Some(format!("Plugin {pid}: action '{action}'"));
                }
                Err(e) => self.status_toast = Some(format!("Plugin action error: {e}")),
            }
        }
    }
}
