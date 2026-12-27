//! Floating overlays and modals for Parget Control Hub (Command Palette, Installer, Power Flyout, Start Menu, Indicator HUD).

use crate::app::{NavTab, PargetHubApp};
use crate::theme::apply_theme;
use data_engine::eval_expression;
use egui::{Align2, Color32, CornerRadius, Frame, RichText, Stroke, Vec2};
use parget_core::{
    FlyoutPosition, IndicatorPosition, PaletteAction, PargetConfig, StartMenuPosition,
    extract_package,
};
use std::collections::HashMap;

impl PargetHubApp {
    pub(crate) fn render_palette_modal(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        let mut close_palette = false;
        let mut chosen_action: Option<PaletteAction> = None;
        egui::Window::new(self.localizer.t("action-open-palette"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.text_edit_singleline(&mut self.palette_query);
                let q = self.palette_query.trim().to_string();
                if !q.is_empty()
                    && let Ok(val) = eval_expression(&q, &HashMap::new())
                {
                    ui.colored_label(self.accent(), format!("= {val}"));
                }
                ui.separator();
                for item in self.palette_engine.search(&q, 9) {
                    if ui
                        .button(format!("{}  —  {}", item.title, item.subtitle))
                        .clicked()
                    {
                        chosen_action = Some(item.action);
                        close_palette = true;
                    }
                }
                ui.separator();
                if ui.button("Close").clicked() {
                    close_palette = true;
                }
            });

        if let Some(action) = chosen_action {
            match action {
                PaletteAction::LoadProfile { id } => {
                    if self.config.apply_profile(&id).is_ok() {
                        apply_theme(
                            ctx,
                            &self.config.theme,
                            self.config.accessibility.high_contrast,
                        );
                        self.status_toast = Some(format!("Activated profile '{id}'"));
                    }
                }
                PaletteAction::ToggleWallpaper => {
                    self.config.wallpaper.enabled = !self.config.wallpaper.enabled;
                }
                PaletteAction::NextWallpaper => {
                    if let Some(next_id) =
                        self.playlist_player.next(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = next_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                        self.monitor_wallpapers.set_shader(None, &next_id);
                        self.status_toast = Some(format!("Switched wallpaper to '{next_id}'"));
                    }
                }
                PaletteAction::OpenPowerFlyout => {
                    self.power_flyout.show(&self.config.power_flyout);
                }
                PaletteAction::OpenStartMenu => {
                    self.start_menu.open = !self.start_menu.open;
                }
                PaletteAction::ToggleDesktopIcons => {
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
                PaletteAction::OpenScenes => {
                    self.tab = NavTab::Scenes;
                }
                PaletteAction::SnapWindow { position } => {
                    let pos = match position.as_str() {
                        "left" => win_bridge::WindowSnapPosition::LeftHalf,
                        "right" => win_bridge::WindowSnapPosition::RightHalf,
                        "top" => win_bridge::WindowSnapPosition::TopHalf,
                        "bottom" => win_bridge::WindowSnapPosition::BottomHalf,
                        "max" => win_bridge::WindowSnapPosition::Maximize,
                        _ => win_bridge::WindowSnapPosition::Center,
                    };
                    let _ = win_bridge::snap_foreground_window(
                        pos,
                        self.config.window_tiling.gap_px,
                        self.config.window_tiling.outer_margin_px,
                    );
                    self.status_toast = Some(format!("Snapped window: {position}"));
                }
                PaletteAction::RestoreOriginalWallpaper => {
                    if let Some(orig) = self.config.ambient_scenes.original_wallpaper_backup.clone()
                    {
                        let _ = win_bridge::set_desktop_wallpaper_path(&orig);
                        self.status_toast = Some(format!("Restored original wallpaper: {orig}"));
                    } else {
                        self.status_toast =
                            Some("No original wallpaper backup stored yet.".to_string());
                    }
                }
                PaletteAction::RestoreTaskbar => {
                    let _ = self.dock.panic_restore();
                    self.status_toast = Some("Stock Windows taskbar restored.".to_string());
                }
                PaletteAction::LockWorkstation => {
                    let _ = win_bridge::lock_workstation();
                }
                PaletteAction::ToggleReduceMotion => {
                    self.config.accessibility.reduce_motion =
                        !self.config.accessibility.reduce_motion;
                }
                PaletteAction::OpenTab { tab } => {
                    self.tab = match tab.as_str() {
                        "island" => NavTab::Island,
                        "dock" => NavTab::Dock,
                        "startmenu" => NavTab::StartMenu,
                        "flyouts" => NavTab::Flyouts,
                        "widgets" => NavTab::Widgets,
                        "wallpapers" => NavTab::Wallpapers,
                        "themes" => NavTab::Themes,
                        "profiles" => NavTab::Profiles,
                        "store" => NavTab::Store,
                        "settings" => NavTab::Settings,
                        _ => NavTab::Overview,
                    };
                }
                PaletteAction::LaunchApp { command } => match win_bridge::shell_open(&command) {
                    Ok(()) => self.status_toast = Some(format!("Launched: {command}")),
                    Err(e) => self.status_toast = Some(format!("Launch error: {e}")),
                },
                PaletteAction::OpenUrl { url } => match win_bridge::shell_open(&url) {
                    Ok(()) => self.status_toast = Some(format!("Opened: {url}")),
                    Err(e) => self.status_toast = Some(format!("Open URL error: {e}")),
                },
                PaletteAction::CopyResult { value } => {
                    self.status_toast = Some(format!("Result: {value}"));
                }
            }
        }
        if close_palette {
            self.palette_open = false;
        }
    }

    pub(crate) fn render_power_flyout_overlay(&mut self, ctx: &egui::Context) {
        if !self.power_flyout.open {
            return;
        }
        let mut close_req = false;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.power_flyout.pending_confirmation.is_some() {
                self.power_flyout.cancel_pending();
            } else {
                close_req = true;
            }
        } else if ctx
            .input(|i| i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowDown))
        {
            self.power_flyout.select_next(&self.config.power_flyout);
        } else if ctx
            .input(|i| i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowUp))
        {
            self.power_flyout.select_prev(&self.config.power_flyout);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            if self.power_flyout.pending_confirmation.is_some() {
                let _ = self.power_flyout.confirm_pending(&self.config.power_flyout);
            } else {
                let _ = self
                    .power_flyout
                    .activate_selected(&self.config.power_flyout);
            }
            if let Some(ref msg) = self.power_flyout.last_status {
                self.status_toast = Some(msg.clone());
            }
        }

        let (anchor, offset) = match self.config.power_flyout.position {
            FlyoutPosition::Center => (Align2::CENTER_CENTER, Vec2::ZERO),
            FlyoutPosition::Top => (Align2::CENTER_TOP, Vec2::new(0.0, 28.0)),
            FlyoutPosition::Bottom => (Align2::CENTER_BOTTOM, Vec2::new(0.0, -28.0)),
            FlyoutPosition::Left => (Align2::LEFT_CENTER, Vec2::new(24.0, 0.0)),
            FlyoutPosition::Right => (Align2::RIGHT_CENTER, Vec2::new(-24.0, 0.0)),
        };

        egui::Window::new("Power Menu Flyout")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(anchor, offset)
            .show(ctx, |ui| {
                self.render_power_flyout_surface(ui, true);
                ui.horizontal(|ui| {
                    if ui.small_button("Dismiss (Esc)").clicked() {
                        close_req = true;
                    }
                });
            });

        if close_req {
            self.power_flyout.hide(&self.config.power_flyout);
        }
    }

    pub(crate) fn render_start_menu_overlay(&mut self, ctx: &egui::Context) {
        if !self.start_menu.open {
            return;
        }
        let mut close_req = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let margin = self.config.start_menu.edge_margin_px;
        let (anchor, offset) = match self.config.start_menu.position {
            StartMenuPosition::Left => (Align2::LEFT_BOTTOM, Vec2::new(margin, -margin)),
            StartMenuPosition::Center => (Align2::CENTER_BOTTOM, Vec2::new(0.0, -margin)),
            StartMenuPosition::Right => (Align2::RIGHT_BOTTOM, Vec2::new(-margin, -margin)),
            StartMenuPosition::Custom => (Align2::CENTER_CENTER, Vec2::ZERO),
        };
        egui::Window::new("Parget Start Menu")
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(anchor, offset)
            .show(ctx, |ui| {
                self.render_start_menu_surface(ui, true);
                ui.horizontal(|ui| {
                    if ui.small_button("Close (Esc)").clicked() {
                        close_req = true;
                    }
                });
            });
        if close_req {
            self.start_menu.open = false;
        }
    }

    pub(crate) fn render_indicator_overlay(&self, ctx: &egui::Context) {
        let Some(ref active) = self.indicators.active else {
            return;
        };
        let (anchor, offset) = match self.config.indicator_flyouts.position {
            IndicatorPosition::TopLeft => (Align2::LEFT_TOP, Vec2::new(20.0, 20.0)),
            IndicatorPosition::TopCenter => (Align2::CENTER_TOP, Vec2::new(0.0, 20.0)),
            IndicatorPosition::TopRight => (Align2::RIGHT_TOP, Vec2::new(-20.0, 20.0)),
            IndicatorPosition::BottomLeft => (Align2::LEFT_BOTTOM, Vec2::new(20.0, -24.0)),
            IndicatorPosition::BottomCenter => (Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0)),
            IndicatorPosition::BottomRight => (Align2::RIGHT_BOTTOM, Vec2::new(-20.0, -24.0)),
        };
        let accent = self.accent();
        egui::Area::new(egui::Id::unique("parget_indicator_hud"))
            .anchor(anchor, offset)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(16, 22, 36, 232))
                    .stroke(Stroke::new(1.0, accent.gamma_multiply(0.65)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        ui.set_min_width(210.0);
                        ui.label(RichText::new(&active.title).strong().color(accent));
                        if !active.subtitle.is_empty() {
                            ui.label(&active.subtitle);
                        }
                        if let Some(p) = active.value {
                            let bar = egui::ProgressBar::new(p).desired_width(190.0);
                            ui.add(if self.config.indicator_flyouts.show_percentage {
                                bar.show_percentage()
                            } else {
                                bar
                            });
                        }
                    });
            });
    }

    pub(crate) fn render_installer_modal(&mut self, ctx: &egui::Context) {
        let Some(path) = self.installer_path.clone() else {
            return;
        };
        let mut close = false;
        egui::Window::new(self.localizer.t("installer-title"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(format!("File: {}", path.display()));
                if let Some(ref report) = self.installer_report {
                    if let Some(ref info) = report.info {
                        ui.label(RichText::new(&info.manifest.name).size(16.0).strong());
                        ui.label(format!(
                            "{} · v{} · by {}",
                            info.manifest.kind, info.manifest.version, info.manifest.author
                        ));
                        ui.separator();
                        ui.label(RichText::new(self.localizer.t("installer-permissions")).strong());
                        if info.manifest.capabilities.is_empty() {
                            ui.label("No special permissions requested.");
                        } else {
                            for cap in &info.manifest.capabilities {
                                ui.label(format!(
                                    "• {} ({:?})",
                                    cap.description(),
                                    cap.risk_level()
                                ));
                            }
                        }
                    }
                    for err in &report.errors {
                        ui.colored_label(Color32::from_rgb(248, 113, 113), err);
                    }
                    ui.horizontal(|ui| {
                        if report.valid
                            && ui.button(self.localizer.t("installer-confirm")).clicked()
                        {
                            if let Some(ref info) = report.info {
                                let dest = PargetConfig::default_data_dir()
                                    .join(info.manifest.kind.extension())
                                    .join(&info.manifest.id);
                                match extract_package(&path, &dest) {
                                    Ok(_) => {
                                        self.status_toast =
                                            Some(format!("Installed {}", info.manifest.name))
                                    }
                                    Err(e) => {
                                        self.status_toast = Some(format!("Install error: {e}"))
                                    }
                                }
                            }
                            close = true;
                        }
                        if ui.button(self.localizer.t("action-cancel")).clicked() {
                            close = true;
                        }
                    });
                }
            });
        if close {
            self.installer_path = None;
            self.installer_report = None;
        }
    }
}
