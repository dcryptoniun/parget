//! Lockscreen view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use module_lockscreen::{LockscreenOverlayContent, render_lockscreen_wallpaper};
use parget_core::PargetConfig;

impl PargetHubApp {
    pub(crate) fn view_lockscreen(&mut self, ui: &mut egui::Ui) {
        card_frame(ui, |ui| {
            ui.heading("Two-Tier Safe Windows 11 Lockscreen");
            ui.label("Tier 1: Dynamic native lockscreen wallpaper rendered to PNG and applied via WinRT UserProfilePersonalizationSettings (zero LogonUI injection).");
            ui.label("Tier 2: Native parget-saver.scr ambient GPU screensaver with optional LockWorkStation() on wake.");
            ui.separator();
            ui.checkbox(
                &mut self.config.lockscreen.dynamic_wallpaper_enabled,
                "Enable dynamic lockscreen wallpaper",
            );
            ui.checkbox(
                &mut self.config.lockscreen.bake_weather,
                "Bake weather card",
            );
            ui.checkbox(
                &mut self.config.lockscreen.bake_agenda,
                "Bake calendar agenda",
            );
            ui.checkbox(&mut self.config.lockscreen.bake_quote, "Bake quote");
            ui.checkbox(
                &mut self.config.lockscreen.require_password_on_wake,
                "Require password on wake (LockWorkStation)",
            );
            ui.add(
                egui::Slider::new(&mut self.config.lockscreen.saver_idle_minutes, 1..=60)
                    .text("Screensaver idle minutes"),
            );
            if ui.button("Generate Lockscreen Wallpaper PNG").clicked() {
                let out = PargetConfig::default_data_dir().join("lockscreen.png");
                match render_lockscreen_wallpaper(
                    &out,
                    1280,
                    720,
                    &self.config.lockscreen,
                    &LockscreenOverlayContent::default(),
                ) {
                    Ok(()) => self.lockscreen_note = format!("Generated {}", out.display()),
                    Err(e) => self.lockscreen_note = format!("Error: {e}"),
                }
            }
            if !self.lockscreen_note.is_empty() {
                ui.colored_label(self.accent(), &self.lockscreen_note);
            }
        });
    }
}
