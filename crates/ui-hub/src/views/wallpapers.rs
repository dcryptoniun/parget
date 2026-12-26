//! Wallpapers view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::{Color32, CornerRadius, Pos2, RichText, ScrollArea, Stroke, Vec2};
use parget_core::{GpuPreference, MultiMonitorMode, WallpaperAdjustments, WallpaperFit};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use worker_wallpaper::{BUILTIN_SHADERS, ShaderUniforms, TryOnDesktopSession, apply_adjustments};

impl PargetHubApp {
    pub(crate) fn view_wallpapers(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let mut force_refresh = false;
        card_frame(ui, |ui| {
            ui.heading(format!(
                "Built-in WGSL Shader Library ({} Presets)",
                BUILTIN_SHADERS.len()
            ));
            if let Some(ref session) = self.try_on.clone() {
                ui.horizontal(|ui| {
                    badge_pill(
                        ui,
                        &format!(
                            "Previewing '{}' · reverts to '{}' in {:.0}s",
                            session.preview_wallpaper,
                            session.previous_wallpaper,
                            session.remaining_secs.max(0.0)
                        ),
                        Color32::from_rgb(251, 191, 36),
                    );
                    if ui.button("Keep").clicked() {
                        self.try_on = None;
                        self.status_toast = Some("Kept previewed wallpaper.".to_string());
                    }
                    if ui.button("Revert Now").clicked() {
                        let prev = session.previous_wallpaper.clone();
                        self.active_shader_preset = prev.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{prev}"));
                        self.monitor_wallpapers.set_shader(None, &prev);
                        self.try_on = None;
                        force_refresh = true;
                        self.status_toast = Some(format!("Reverted to '{prev}'."));
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                for s in BUILTIN_SHADERS {
                    if ui
                        .selectable_label(self.active_shader_preset == s.id, s.name)
                        .clicked()
                    {
                        self.active_shader_preset = s.id.to_string();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{}", s.id));
                        self.monitor_wallpapers.set_shader(None, s.id);
                        self.try_on = None;
                        force_refresh = true;
                    }
                }
                if ui.button("Try Next (60s)").clicked() {
                    let prev = self.active_shader_preset.clone();
                    if let Some(next_id) =
                        self.playlist_player.next(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = next_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                        self.monitor_wallpapers.set_shader(None, &next_id);
                        self.try_on = Some(TryOnDesktopSession::start(
                            prev,
                            next_id,
                            TryOnDesktopSession::DEFAULT_DURATION_SECS,
                        ));
                        force_refresh = true;
                    }
                }
            });
            let preview_size = Vec2::new(560.0, 200.0);
            let (rect, resp) = ui.allocate_exact_size(preview_size, egui::Sense::hover());
            if let Some(pos) = resp.hover_pos() {
                self.sim_mouse_x = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                self.sim_mouse_y = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
            }
            let now = Instant::now();
            if force_refresh
                || self.shader_preview_tex.is_none()
                || now.duration_since(self.last_shader_preview) >= Duration::from_millis(120)
            {
                self.last_shader_preview = now;
                let t =
                    self.start_time.elapsed().as_secs_f32() * self.config.wallpaper.playback_speed;
                let u = ShaderUniforms::new(
                    192.0,
                    108.0,
                    self.sim_mouse_x,
                    self.sim_mouse_y,
                    t,
                    self.measures.spectrum.as_ref(),
                );
                let tint = if self.config.wallpaper.match_media_accent {
                    worker_wallpaper::parse_hex_rgb(&self.measures.media.dominant_color_hex)
                } else {
                    None
                };
                let raw = worker_wallpaper::render_shader_cpu_image_tinted(
                    &self.active_shader_preset,
                    192,
                    108,
                    u,
                    tint,
                );
                let fitted = worker_wallpaper::apply_wallpaper_fit(
                    &raw,
                    192,
                    108,
                    self.config.wallpaper.adjustments.fit,
                );
                let img = apply_adjustments(&fitted, &self.config.wallpaper.adjustments);
                let color_img = egui::ColorImage::from_rgb(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                if let Some(tex) = &mut self.shader_preview_tex {
                    tex.set(color_img, egui::TextureOptions::LINEAR);
                } else {
                    self.shader_preview_tex = Some(ui.ctx().load_texture(
                        "parget_shader_preview",
                        color_img,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            if let Some(ref tex) = self.shader_preview_tex {
                ui.painter().image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0, accent.gamma_multiply(0.5)),
                egui::StrokeKind::Inside,
            );
            ui.horizontal_wrapped(|ui| {
                for m in self.monitor_wallpapers.states() {
                    let status = if m.is_paused() { "Paused" } else { "Active" };
                    badge_pill(
                        ui,
                        &format!("{}: {} ({status})", m.monitor_id, m.shader_id),
                        if m.is_paused() {
                            Color32::from_rgb(251, 191, 36)
                        } else {
                            accent
                        },
                    );
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.heading("Color, Flip & Fit");
                let adj = &mut self.config.wallpaper.adjustments;
                ui.add(egui::Slider::new(&mut adj.brightness, 0.2..=2.0).text("Brightness"));
                ui.add(egui::Slider::new(&mut adj.contrast, 0.2..=2.0).text("Contrast"));
                ui.add(egui::Slider::new(&mut adj.saturation, 0.0..=2.5).text("Saturation"));
                ui.add(egui::Slider::new(&mut adj.hue_shift_deg, -180.0..=180.0).text("Hue °"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut adj.flip_horizontal, "Flip H");
                    ui.checkbox(&mut adj.flip_vertical, "Flip V");
                });
                egui::ComboBox::from_label("Fit")
                    .selected_text(format!("{:?}", adj.fit))
                    .show_ui(ui, |ui| {
                        for fit in [
                            WallpaperFit::Fill,
                            WallpaperFit::Fit,
                            WallpaperFit::Stretch,
                            WallpaperFit::Center,
                            WallpaperFit::Tile,
                        ] {
                            ui.selectable_value(&mut adj.fit, fit, format!("{fit:?}"));
                        }
                    });
                if ui.button("Reset Adjustments").clicked() {
                    *adj = WallpaperAdjustments::default();
                }
            });

            card_frame(ui, |ui| {
                ui.heading("Playlists & Hotkeys");
                ui.checkbox(
                    &mut self.config.wallpaper.playlist.enabled,
                    "Auto-rotate playlist",
                );
                ui.checkbox(&mut self.config.wallpaper.playlist.shuffle, "Shuffle order");
                ui.add(
                    egui::Slider::new(&mut self.config.wallpaper.playlist.interval_secs, 10..=3600)
                        .text("Interval (s)"),
                );
                ui.horizontal(|ui| {
                    if ui.button("Prev").clicked()
                        && let Some(prev_id) =
                            self.playlist_player.prev(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = prev_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{prev_id}"));
                        self.monitor_wallpapers.set_shader(None, &prev_id);
                    }
                    if ui.button("Next Wallpaper").clicked()
                        && let Some(next_id) =
                            self.playlist_player.next(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = next_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                        self.monitor_wallpapers.set_shader(None, &next_id);
                    }
                });
                ui.separator();
                ui.label(
                    RichText::new("Ctrl+Alt+P Pause  ·  Ctrl+Alt+M Mute  ·  Ctrl+Alt+N Next")
                        .size(11.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.checkbox(
                    &mut self.config.wallpaper.match_media_accent,
                    "Match UI accent to active media",
                );
            });
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Smart Pause, Hybrid GPU & Multi-Monitor");
            ui.horizontal(|ui| {
                ui.label("GPU:");
                ui.selectable_value(
                    &mut self.config.wallpaper.gpu_preference,
                    GpuPreference::Integrated,
                    "Integrated (0% dGPU)",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.gpu_preference,
                    GpuPreference::Auto,
                    "Auto",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.gpu_preference,
                    GpuPreference::Discrete,
                    "Discrete",
                );
            });
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.config.wallpaper.monitor_mode,
                    MultiMonitorMode::Independent,
                    "Per-Display",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.monitor_mode,
                    MultiMonitorMode::Span,
                    "Span",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.monitor_mode,
                    MultiMonitorMode::Duplicate,
                    "Duplicate",
                );
            });
            ui.add(
                egui::Slider::new(&mut self.config.wallpaper.target_fps, 15..=240)
                    .text("Target FPS"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.wallpaper.playback_speed, 0.25..=4.0)
                    .text("Playback Speed"),
            );
            ui.checkbox(&mut self.config.wallpaper.mute_audio, "Mute Video Audio");
            ui.checkbox(
                &mut self.config.wallpaper.auto_software_fallback,
                "Auto GPU → CPU Software Fallback",
            );
            ui.separator();
            let rules = &mut self.config.wallpaper.smart_pause;
            ui.checkbox(&mut rules.pause_on_fullscreen, "Pause on Fullscreen app");
            ui.checkbox(&mut rules.pause_on_maximized, "Pause on Maximized window");
            ui.checkbox(&mut rules.per_monitor_pause, "Per-monitor pause scope");
            ui.checkbox(
                &mut rules.pause_on_other_audio,
                "Pause on other audio playing",
            );
            ui.checkbox(&mut rules.pause_on_battery, "Pause on Battery power");
            ui.checkbox(&mut rules.pause_on_battery_saver, "Pause on Battery Saver");
            ui.checkbox(&mut rules.pause_on_rdp, "Pause on Remote Desktop (RDP)");
            ui.add(
                egui::Slider::new(&mut rules.gpu_usage_threshold_percent, 0..=100)
                    .text("GPU pause threshold %"),
            );
        });

        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.heading("Playlist Items Manager");
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.playlist_add_draft);
                    if ui.button("Add").clicked() && !self.playlist_add_draft.trim().is_empty() {
                        let item = self.playlist_add_draft.trim().to_string();
                        if !self.config.wallpaper.playlist.items.contains(&item) {
                            self.config.wallpaper.playlist.items.push(item);
                        }
                        self.playlist_add_draft.clear();
                    }
                    if ui.button("+ Active").clicked()
                        && !self
                            .config
                            .wallpaper
                            .playlist
                            .items
                            .contains(&self.active_shader_preset)
                    {
                        self.config
                            .wallpaper
                            .playlist
                            .items
                            .push(self.active_shader_preset.clone());
                    }
                });
                let mut move_pair: Option<(usize, usize)> = None;
                let mut del_idx: Option<usize> = None;
                let len = self.config.wallpaper.playlist.items.len();
                for (i, item) in self.config.wallpaper.playlist.items.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}. {item}", i + 1));
                        if i > 0 && ui.small_button("↑").clicked() {
                            move_pair = Some((i, i - 1));
                        }
                        if i + 1 < len && ui.small_button("↓").clicked() {
                            move_pair = Some((i, i + 1));
                        }
                        if ui.small_button("✕").clicked() {
                            del_idx = Some(i);
                        }
                    });
                }
                if let Some((a, b)) = move_pair {
                    self.config.wallpaper.playlist.items.swap(a, b);
                }
                if let Some(i) = del_idx {
                    self.config.wallpaper.playlist.items.remove(i);
                }
            });

            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.heading("Local Wallpaper Folder Scanner");
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.wallpaper_scan_dir);
                    if ui.button("Scan").clicked() {
                        let p = PathBuf::from(self.wallpaper_scan_dir.trim());
                        self.scanned_wallpapers = worker_wallpaper::scan_wallpaper_folder(&p, 200);
                        self.status_toast = Some(format!(
                            "Scanned {} wallpaper assets from {}",
                            self.scanned_wallpapers.len(),
                            p.display()
                        ));
                    }
                });
                ScrollArea::vertical()
                    .id_salt("wp_scan_results")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        if self.scanned_wallpapers.is_empty() {
                            ui.label(
                                RichText::new("Scan a folder to discover .png, .jpg, .mp4, .webm, .wgsl, and .pgwall assets.")
                                    .size(11.0)
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );
                        }
                        for entry in &self.scanned_wallpapers {
                            ui.horizontal(|ui| {
                                badge_pill(ui, &format!("{:?}", entry.kind), accent);
                                if ui.small_button(&entry.name).clicked() {
                                    self.config.wallpaper.active_wallpaper =
                                        Some(entry.path.display().to_string());
                                    self.status_toast =
                                        Some(format!("Selected asset: {}", entry.name));
                                }
                            });
                        }
                    });
            });
        });
    }
}
