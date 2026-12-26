//! Themes view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use crate::theme::apply_theme;
use parget_core::{SurfaceMaterial, ThemeConfig};

impl PargetHubApp {
    pub(crate) fn view_themes(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if ui.button("Obsidian Sky").clicked() {
                self.config.theme = ThemeConfig::default();
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
            if ui.button("OLED Midnight").clicked() {
                self.config.theme = ThemeConfig {
                    name: "OLED Midnight".to_string(),
                    bg_hex: "#000000".to_string(),
                    surface_hex: "#0A0C12".to_string(),
                    accent_hex: "#38BDF8".to_string(),
                    accent_secondary_hex: "#6366F1".to_string(),
                    material: SurfaceMaterial::Solid,
                    ..ThemeConfig::default()
                };
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
            if ui.button("Violet Dusk").clicked() {
                self.config.theme = ThemeConfig {
                    name: "Violet Dusk".to_string(),
                    bg_hex: "#100C1C".to_string(),
                    surface_hex: "#1F1833".to_string(),
                    accent_hex: "#A78BFA".to_string(),
                    accent_secondary_hex: "#F472B6".to_string(),
                    material: SurfaceMaterial::Acrylic,
                    ..ThemeConfig::default()
                };
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
        });
        ui.add_space(8.0);
        card_frame(ui, |ui| {
            ui.heading("Design Tokens (.pgtheme)");
            ui.horizontal(|ui| {
                ui.label("Accent Hex:");
                ui.text_edit_singleline(&mut self.config.theme.accent_hex);
            });
            ui.add(
                egui::Slider::new(&mut self.config.theme.corner_radius, 2.0..=24.0)
                    .text("Corner radius"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.theme.spring_stiffness, 100.0..=600.0)
                    .text("Spring stiffness"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.theme.spring_damping, 10.0..=60.0)
                    .text("Spring damping"),
            );
            if ui.button("Apply Live Theme").clicked() {
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
        });
    }
}
