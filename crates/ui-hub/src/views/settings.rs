//! Settings view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use crate::theme::apply_theme;
use parget_core::{
    APP_NAME, LEAD_DEVELOPER, Localizer, MSIX_IDENTITY, PACKAGE_ID, PargetConfig, STUDIO_NAME,
    SuiteBundle, UiMode, export_suite_pack,
};
use worker_wallpaper::DEFAULT_AURORA_WGSL;

impl PargetHubApp {
    pub(crate) fn view_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        card_frame(ui, |ui| {
            ui.heading("Identity & Localization");
            ui.label(format!(
                "App: {APP_NAME}  |  Studio: {STUDIO_NAME}  |  Lead: {LEAD_DEVELOPER}"
            ));
            ui.label(format!(
                "Reverse-DNS: {PACKAGE_ID}  |  MSIX Identity: {MSIX_IDENTITY}"
            ));
            ui.horizontal(|ui| {
                ui.label("Locale:");
                for loc in Localizer::supported_locales() {
                    if ui
                        .selectable_label(self.config.locale == *loc, *loc)
                        .clicked()
                    {
                        self.config.locale = (*loc).to_string();
                        self.localizer = Localizer::new(loc);
                        self.config.accessibility.rtl = self.localizer.is_rtl();
                    }
                }
            });
            ui.checkbox(
                &mut self.config.accessibility.reduce_motion,
                "Reduce Motion",
            );
            if ui
                .checkbox(
                    &mut self.config.accessibility.high_contrast,
                    "High Contrast",
                )
                .changed()
            {
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
            ui.separator();
            let mut autostart = self.config.start_on_login;
            if ui
                .checkbox(&mut autostart, "Start Parget when Windows signs in")
                .changed()
            {
                self.config.start_on_login = autostart;
                let exe = std::env::current_exe()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "parget-hub.exe".to_string());
                match win_bridge::set_launch_at_login(autostart, &exe) {
                    Ok(()) => {
                        self.status_toast = Some(if autostart {
                            "Enabled start on Windows sign-in.".to_string()
                        } else {
                            "Disabled start on Windows sign-in.".to_string()
                        });
                    }
                    Err(e) => self.status_toast = Some(format!("Startup registry error: {e}")),
                }
            }
            ui.separator();
            if ui.button("Export Full Suite Backup (.pgpack)").clicked() {
                let out = PargetConfig::default_data_dir()
                    .join("exports")
                    .join("parget-backup.pgpack");
                let skin_toml = toml::to_string_pretty(&self.studio.layout).ok();
                match export_suite_pack(
                    &out,
                    &SuiteBundle {
                        id: "custom.hub-backup",
                        name: "Parget Suite Backup",
                        version: env!("CARGO_PKG_VERSION"),
                        author: LEAD_DEVELOPER,
                        description: "Exported from Parget Control Hub",
                        config: &self.config,
                        skin_toml: skin_toml.as_deref(),
                        shader_wgsl: Some(DEFAULT_AURORA_WGSL),
                        tags: vec!["backup".to_string(), "suite".to_string()],
                    },
                ) {
                    Ok(()) => self.status_toast = Some(format!("Exported {}", out.display())),
                    Err(e) => self.status_toast = Some(format!("Backup error: {e}")),
                }
            }
        });

        if self.config.ui_mode == UiMode::Power {
            ui.add_space(8.0);
            card_frame(ui, |ui| {
                ui.heading("Power Mode — Raw config.toml");
                ui.add(
                    egui::TextEdit::multiline(&mut self.raw_toml_buffer)
                        .code_editor()
                        .desired_rows(12)
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Apply TOML").clicked() {
                    match toml::from_str::<PargetConfig>(&self.raw_toml_buffer) {
                        Ok(parsed) => {
                            if let Err(e) = parsed.validate() {
                                self.status_toast = Some(format!("Validation failed: {e}"));
                            } else {
                                self.config = parsed;
                                apply_theme(
                                    ctx,
                                    &self.config.theme,
                                    self.config.accessibility.high_contrast,
                                );
                                self.status_toast = Some("Applied Power Mode TOML.".to_string());
                            }
                        }
                        Err(e) => self.status_toast = Some(format!("TOML error: {e}")),
                    }
                }
            });
        }
    }
}
