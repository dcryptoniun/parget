//! Profiles view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use crate::theme::apply_theme;
use egui::{Align, Layout, RichText};

impl PargetHubApp {
    pub(crate) fn view_profiles(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut load_id = None;
        for p in &self.config.profiles {
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&p.name).size(15.0).strong());
                        ui.label(&p.description);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let active = self.config.active_profile == p.id;
                        if ui
                            .button(if active { "Active" } else { "Activate" })
                            .clicked()
                        {
                            load_id = Some(p.id.clone());
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
        if let Some(id) = load_id
            && self.config.apply_profile(&id).is_ok()
        {
            apply_theme(
                ctx,
                &self.config.theme,
                self.config.accessibility.high_contrast,
            );
            self.status_toast = Some(format!("Activated profile '{id}'"));
        }
    }
}
