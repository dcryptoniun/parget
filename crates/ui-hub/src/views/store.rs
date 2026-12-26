//! Store view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::{Align, Color32, Layout, RichText};
use parget_core::PackageKind;

impl PargetHubApp {
    pub(crate) fn view_store(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut self.registry_query.text);
            ui.checkbox(&mut self.registry_query.verified_only, "Verified only");
        });
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.registry_query.kind.is_none(), "All")
                .clicked()
            {
                self.registry_query.kind = None;
            }
            for kind in PackageKind::ALL {
                if ui
                    .selectable_label(self.registry_query.kind == Some(kind), kind.to_string())
                    .clicked()
                {
                    self.registry_query.kind = Some(kind);
                }
            }
        });
        ui.add_space(6.0);
        for entry in self.registry.search(&self.registry_query) {
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("{}  {}", entry.name, entry.kind)).strong());
                        ui.label(&entry.description);
                        ui.label(
                            RichText::new(format!(
                                "by {} · v{} · {} downloads",
                                entry.author, entry.version, entry.downloads
                            ))
                            .size(11.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Queue").clicked() {
                            self.status_toast = Some(format!(
                                "Queued {} from {}",
                                entry.id, self.registry.repository
                            ));
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
    }
}
