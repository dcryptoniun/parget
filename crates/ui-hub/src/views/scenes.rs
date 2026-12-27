//! Procedural time-of-day Ambient Scenes Gallery, Depth-Occluded Clock preview,
//! live 24-hour mouse scrubbing, palette extraction, and safe original-wallpaper restoration.

use crate::app::PargetHubApp;
use crate::components::{badge_pill, card_frame};
use crate::theme::{apply_theme, hex_color};
use egui::{Color32, CornerRadius, Pos2, RichText, Sense, Stroke, Vec2};
use parget_core::SceneClockStyle;
use worker_wallpaper::{
    BUILTIN_SCENES, DepthClockStyle, SceneDiskCache, default_scene_cache_dir,
    extract_palette_from_image, find_scene, render_depth_clock, render_scene,
};

fn map_clock_style(style: SceneClockStyle) -> DepthClockStyle {
    match style {
        SceneClockStyle::Minimal => DepthClockStyle::Minimal,
        SceneClockStyle::EditorialTall => DepthClockStyle::EditorialTall,
        SceneClockStyle::GlassPill => DepthClockStyle::GlassPill,
    }
}

impl PargetHubApp {
    pub(crate) fn view_scenes(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let accent = self.accent();
        let active_id = self.config.ambient_scenes.active_scene.clone();
        let active_desc = find_scene(&active_id).unwrap_or(&BUILTIN_SCENES[0]);

        ui.horizontal_wrapped(|ui| {
            ui.heading("Time-of-Day Ambient Scenes");
            badge_pill(
                ui,
                &format!("{} Procedural Scenes", BUILTIN_SCENES.len()),
                accent,
            );
            badge_pill(ui, "Zero Image Files · 10m Cache", self.accent2());
            ui.checkbox(
                &mut self.config.ambient_scenes.auto_time_of_day,
                "Follow System Time (10m cadence)",
            );
            ui.checkbox(
                &mut self.config.ambient_scenes.auto_extract_palette,
                "Auto-tint Suite from Scene",
            );
        });
        ui.label(
            RichText::new(
                "Move your pointer horizontally across the preview canvas to scrub the full 24-hour lighting cycle live.",
            )
            .size(11.5)
            .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(6.0);

        // Live Scrubbable Hero Preview + Extracted Palette + Depth Clock Controls
        let mut force_render = self.scene_preview_tex.is_none();
        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(active_desc.name).size(16.0).strong());
                    let hr = self.config.ambient_scenes.preview_hour.rem_euclid(24.0);
                    let hh = hr.floor() as u32;
                    let mm = ((hr.fract() * 60.0).floor() as u32).min(59);
                    badge_pill(ui, &format!("{hh:02}:{mm:02}"), accent);
                });
                ui.label(
                    RichText::new(active_desc.subtitle)
                        .size(11.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );

                let preview_size = Vec2::new(560.0, 260.0);
                let (rect, resp) = ui.allocate_exact_size(preview_size, Sense::hover());
                if let Some(pos) = resp.hover_pos() {
                    let norm_x = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                    let scrubbed_hour = norm_x * 24.0;
                    if (scrubbed_hour - self.config.ambient_scenes.preview_hour).abs() > 0.08 {
                        self.config.ambient_scenes.preview_hour = scrubbed_hour;
                        force_render = true;
                    }
                }

                let hour_slider = ui.add(
                    egui::Slider::new(&mut self.config.ambient_scenes.preview_hour, 0.0..=23.95)
                        .text("Hour of Day"),
                );
                if hour_slider.changed() {
                    force_render = true;
                }

                if force_render || self.scene_preview_dirty {
                    self.scene_preview_dirty = false;
                    let hr = self.config.ambient_scenes.preview_hour.rem_euclid(24.0);
                    let rendered = render_scene(active_desc.id, 320, 180, hr);
                    let pal = extract_palette_from_image(&rendered.image);
                    self.last_scene_palette = Some(pal);

                    let final_img = if self.config.ambient_scenes.clock_enabled {
                        let hh = hr.floor() as u32;
                        let mm = ((hr.fract() * 60.0).floor() as u32).min(59);
                        let time_str = if self.config.ambient_scenes.clock_use_24h {
                            format!("{hh:02}:{mm:02}")
                        } else {
                            let h12 = match hh % 12 {
                                0 => 12,
                                v => v,
                            };
                            format!("{h12:02}:{mm:02}")
                        };
                        let date_opt = if self.config.ambient_scenes.clock_show_date {
                            Some("Sun")
                        } else {
                            None
                        };
                        render_depth_clock(
                            &rendered,
                            &time_str,
                            date_opt,
                            map_clock_style(self.config.ambient_scenes.clock_style),
                            self.config.ambient_scenes.clock_depth_occlusion,
                            f32::from(active_desc.clock_y_permille) / 1000.0,
                            self.config.ambient_scenes.clock_opacity,
                        )
                    } else {
                        rendered.image
                    };

                    let color_img = egui::ColorImage::from_rgb(
                        [final_img.width() as usize, final_img.height() as usize],
                        final_img.as_raw(),
                    );
                    if let Some(tex) = &mut self.scene_preview_tex {
                        tex.set(color_img, egui::TextureOptions::LINEAR);
                    } else {
                        self.scene_preview_tex = Some(ctx.load_texture(
                            "parget_scene_preview",
                            color_img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }

                if let Some(ref tex) = self.scene_preview_tex {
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
                    Stroke::new(1.0, accent.gamma_multiply(0.55)),
                    egui::StrokeKind::Inside,
                );

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Apply Scene to Desktop").clicked() {
                        if self.config.ambient_scenes.original_wallpaper_backup.is_none()
                            && let Ok(old) = win_bridge::get_desktop_wallpaper_path()
                            && !old.trim().is_empty()
                        {
                            self.config.ambient_scenes.original_wallpaper_backup = Some(old);
                        }
                        let cache = SceneDiskCache::new(
                            default_scene_cache_dir(),
                            self.config.ambient_scenes.cache_max_entries,
                        );
                        let hr = self.config.ambient_scenes.preview_hour;
                        let rendered = render_scene(active_desc.id, 1280, 720, hr);
                        let img = if self.config.ambient_scenes.clock_enabled {
                            let hh = hr.rem_euclid(24.0).floor() as u32;
                            let mm = ((hr.rem_euclid(24.0).fract() * 60.0).floor() as u32).min(59);
                            render_depth_clock(
                                &rendered,
                                &format!("{hh:02}:{mm:02}"),
                                self.config.ambient_scenes.clock_show_date.then_some("Today"),
                                map_clock_style(self.config.ambient_scenes.clock_style),
                                self.config.ambient_scenes.clock_depth_occlusion,
                                f32::from(active_desc.clock_y_permille) / 1000.0,
                                self.config.ambient_scenes.clock_opacity,
                            )
                        } else {
                            rendered.image
                        };
                        match cache.store(active_desc.id, 1280, 720, hr, &img) {
                            Ok(path) => {
                                let p_str = path.display().to_string();
                                let _ = win_bridge::set_desktop_wallpaper_path(&p_str);
                                if self.config.ambient_scenes.auto_extract_palette {
                                    let pal = extract_palette_from_image(&img);
                                    self.config.theme.accent_hex = pal.accent_hex;
                                    self.config.theme.accent_secondary_hex =
                                        pal.accent_secondary_hex;
                                    apply_theme(
                                        ctx,
                                        &self.config.theme,
                                        self.config.accessibility.high_contrast,
                                    );
                                }
                                self.status_toast = Some(format!(
                                    "Applied '{}' scene ({p_str})",
                                    active_desc.name
                                ));
                            }
                            Err(e) => self.status_toast = Some(format!("Scene render error: {e}")),
                        }
                    }

                    if ui.button("Restore My Old Wallpaper").clicked() {
                        if let Some(orig) =
                            self.config.ambient_scenes.original_wallpaper_backup.clone()
                        {
                            let _ = win_bridge::set_desktop_wallpaper_path(&orig);
                            self.status_toast =
                                Some(format!("Restored original wallpaper: {orig}"));
                        } else {
                            self.status_toast = Some(
                                "No original wallpaper backup stored yet (captured automatically on first apply)."
                                    .to_string(),
                            );
                        }
                    }
                });
            });

            card_frame(ui, |ui| {
                ui.set_min_width(250.0);
                ui.heading("Depth Clock");
                let sc = &mut self.config.ambient_scenes;
                if ui.checkbox(&mut sc.clock_enabled, "Show Clock in Scene").changed() {
                    self.scene_preview_dirty = true;
                }
                if ui
                    .checkbox(
                        &mut sc.clock_depth_occlusion,
                        "Tuck Behind Peaks & Towers",
                    )
                    .changed()
                {
                    self.scene_preview_dirty = true;
                }
                ui.checkbox(
                    &mut sc.clock_auto_calm_spot,
                    "Auto Calm-Spot on Photos",
                );
                if ui.checkbox(&mut sc.clock_show_date, "Show Date Line").changed() {
                    self.scene_preview_dirty = true;
                }
                if ui.checkbox(&mut sc.clock_use_24h, "24-Hour Format").changed() {
                    self.scene_preview_dirty = true;
                }
                let mut style = sc.clock_style;
                egui::ComboBox::from_label("Style")
                    .selected_text(format!("{style:?}"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut style, SceneClockStyle::Minimal, "Minimal");
                        ui.selectable_value(
                            &mut style,
                            SceneClockStyle::EditorialTall,
                            "Editorial Tall",
                        );
                        ui.selectable_value(&mut style, SceneClockStyle::GlassPill, "Glass Pill");
                    });
                if style != sc.clock_style {
                    sc.clock_style = style;
                    self.scene_preview_dirty = true;
                }
                if ui
                    .add(egui::Slider::new(&mut sc.clock_opacity, 0.15..=1.0).text("Opacity"))
                    .changed()
                {
                    self.scene_preview_dirty = true;
                }
                ui.add(
                    egui::Slider::new(&mut sc.cache_max_entries, 4..=200)
                        .text("Disk Cache Cap"),
                );

                ui.separator();
                ui.heading("Extracted Palette");
                if let Some(ref pal) = self.last_scene_palette {
                    let swatches = [
                        ("Accent", &pal.accent_hex),
                        ("Secondary", &pal.accent_secondary_hex),
                        ("Dark Surface", &pal.surface_dark_hex),
                        ("Light Surface", &pal.surface_light_hex),
                    ];
                    for (name, hex) in swatches {
                        let col = hex_color(hex, accent);
                        ui.horizontal(|ui| {
                            let (r, _) =
                                ui.allocate_exact_size(Vec2::new(18.0, 14.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(4), col);
                            ui.label(format!("{name}: {hex}"));
                        });
                    }
                    if ui.button("Apply Palette to Suite").clicked() {
                        self.config.theme.accent_hex = pal.accent_hex.clone();
                        self.config.theme.accent_secondary_hex = pal.accent_secondary_hex.clone();
                        apply_theme(
                            ctx,
                            &self.config.theme,
                            self.config.accessibility.high_contrast,
                        );
                        self.status_toast = Some(format!(
                            "Applied extracted palette ({} / {})",
                            pal.accent_hex, pal.accent_secondary_hex
                        ));
                    }
                }
            });
        });

        ui.add_space(10.0);

        // 12-Scene Selector Grid
        card_frame(ui, |ui| {
            ui.heading("Scene Gallery (Click to Preview)");
            for row in BUILTIN_SCENES.chunks(4) {
                ui.horizontal(|ui| {
                    for desc in row {
                        let selected = self.config.ambient_scenes.active_scene == desc.id;
                        let btn = egui::Button::new(RichText::new(desc.name).strong().color(
                            if selected {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(208, 218, 232)
                            },
                        ))
                        .fill(if selected {
                            accent
                        } else {
                            Color32::from_rgb(28, 36, 54)
                        });
                        if ui.add_sized([185.0, 42.0], btn).clicked() {
                            self.config.ambient_scenes.active_scene = desc.id.to_string();
                            self.scene_preview_dirty = true;
                        }
                    }
                });
            }
        });
    }
}
