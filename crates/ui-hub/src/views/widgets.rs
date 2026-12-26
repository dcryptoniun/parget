//! Widgets view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::{Color32, CornerRadius, Pos2, RichText, Stroke, Vec2};
use module_widgets::{
    WidgetPreset, detect_alignment_guides, import_rainmeter_ini, import_rainmeter_rmskin,
    snap_to_grid,
};
use parget_core::{PargetConfig, SurfaceMaterial, validate_package};
use std::path::PathBuf;

impl PargetHubApp {
    pub(crate) fn view_widgets(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.studio.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                self.studio.undo();
            }
            if ui
                .add_enabled(self.studio.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                self.studio.redo();
            }
            ui.separator();
            if ui.button("+ Clock").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::Clock));
            }
            if ui.button("+ Vitals").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::SystemVitals));
            }
            if ui.button("+ FFT").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::AudioSpectrum));
            }
            if ui.button("+ Net").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::NetworkSpeed));
            }
            if ui.button("+ Battery").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::BatteryCard));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.config.widgets.snap_to_grid, "Snap to Grid");
            ui.add(egui::Slider::new(&mut self.config.widgets.grid_size, 8.0..=32.0).text("Grid"));
            ui.checkbox(
                &mut self.config.widgets.survive_show_desktop,
                "Win+D Survival",
            );
            ui.checkbox(&mut self.config.widgets.lock_all, "Click-through Lock");
            if let Some(sel_id) = self.selected_widget_id.clone() {
                if ui.button("Duplicate").clicked() {
                    self.selected_widget_id = self.studio.duplicate(&sel_id);
                }
                if ui.button("Lock/Unlock").clicked() {
                    self.studio.toggle_lock(&sel_id);
                }
                if ui.button("Forward").clicked() {
                    self.studio.bring_forward(&sel_id);
                }
                if ui.button("Backward").clicked() {
                    self.studio.send_backward(&sel_id);
                }
                if ui.button("Delete").clicked() {
                    self.studio.delete(&sel_id);
                    self.selected_widget_id = None;
                }
            }
            if ui.button("Export .pgskin").clicked() {
                let out = PargetConfig::default_data_dir()
                    .join("exports")
                    .join("studio-export.pgskin");
                match module_widgets::export_pgskin(
                    &out,
                    "custom.studio-skin",
                    "1.0.0",
                    &self.studio.layout,
                ) {
                    Ok(()) => self.status_toast = Some(format!("Exported {}", out.display())),
                    Err(e) => self.status_toast = Some(format!("Export error: {e}")),
                }
            }
        });

        let (canvas_rect, _) =
            ui.allocate_exact_size(Vec2::new(640.0, 400.0), egui::Sense::hover());
        ui.painter().rect_filled(
            canvas_rect,
            CornerRadius::same(14),
            Color32::from_rgb(13, 17, 29),
        );
        ui.painter().rect_stroke(
            canvas_rect,
            CornerRadius::same(14),
            Stroke::new(1.0, Color32::from_rgb(45, 58, 82)),
            egui::StrokeKind::Inside,
        );

        let guides = self
            .selected_widget_id
            .as_deref()
            .map(|id| detect_alignment_guides(&self.studio.layout.widgets, id, 4.0))
            .unwrap_or_default();
        for g in guides {
            if g.vertical {
                let x = canvas_rect.min.x + g.position;
                ui.painter().line_segment(
                    [
                        Pos2::new(x, canvas_rect.min.y),
                        Pos2::new(x, canvas_rect.max.y),
                    ],
                    Stroke::new(1.0, accent.gamma_multiply(0.5)),
                );
            } else {
                let y = canvas_rect.min.y + g.position;
                ui.painter().line_segment(
                    [
                        Pos2::new(canvas_rect.min.x, y),
                        Pos2::new(canvas_rect.max.x, y),
                    ],
                    Stroke::new(1.0, accent.gamma_multiply(0.5)),
                );
            }
        }

        let snap_on = self.config.widgets.snap_to_grid;
        let grid = self.config.widgets.grid_size;
        let mut clicked_id = None;
        for w in &mut self.studio.layout.widgets {
            if !w.visible {
                continue;
            }
            let min = canvas_rect.min + Vec2::new(w.x, w.y);
            let rect = egui::Rect::from_min_size(min, Vec2::new(w.width, w.height));
            let resp = ui.interact(
                rect,
                ui.make_persistent_id(&w.id),
                egui::Sense::click_and_drag(),
            );
            if resp.clicked() || resp.drag_started() {
                clicked_id = Some(w.id.clone());
            }
            if resp.dragged() && !self.config.widgets.lock_all && !w.locked {
                let delta = resp.drag_delta();
                let (nx, ny) = snap_to_grid(w.x + delta.x, w.y + delta.y, grid, snap_on);
                w.x = nx.clamp(0.0, (canvas_rect.width() - w.width).max(0.0));
                w.y = ny.clamp(0.0, (canvas_rect.height() - w.height).max(0.0));
            }
            let selected = self.selected_widget_id.as_deref() == Some(w.id.as_str());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(26, 34, 54));
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(
                    if selected { 1.8 } else { 1.0 },
                    if selected {
                        accent
                    } else {
                        Color32::from_rgb(64, 78, 108)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            let title = if w.locked {
                format!("{} [locked]", w.title)
            } else {
                w.title.clone()
            };
            ui.painter().text(
                rect.min + Vec2::new(12.0, 12.0),
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::proportional(13.0),
                Color32::WHITE,
            );
            draw_widget_meters(ui, rect, w, &self.measures, &self.sensors, accent);
        }
        if let Some(id) = clicked_id {
            self.selected_widget_id = Some(id);
        }

        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.heading("Selected Widget Inspector");
                if let Some(sel_id) = self.selected_widget_id.clone()
                    && let Some(w) = self
                        .studio
                        .layout
                        .widgets
                        .iter_mut()
                        .find(|w| w.id == sel_id)
                {
                    ui.horizontal(|ui| {
                        ui.label("Title:");
                        ui.text_edit_singleline(&mut w.title);
                    });
                    egui::ComboBox::from_label("Material")
                        .selected_text(format!("{:?}", w.material))
                        .show_ui(ui, |ui| {
                            for m in [
                                SurfaceMaterial::Transparent,
                                SurfaceMaterial::Blur,
                                SurfaceMaterial::Acrylic,
                                SurfaceMaterial::Mica,
                                SurfaceMaterial::Solid,
                            ] {
                                ui.selectable_value(&mut w.material, m, format!("{m:?}"));
                            }
                        });
                    ui.add(egui::Slider::new(&mut w.opacity, 0.2..=1.0).text("Opacity"));
                    ui.add(egui::Slider::new(&mut w.width, 120.0..=560.0).text("Width"));
                    ui.add(egui::Slider::new(&mut w.height, 64.0..=360.0).text("Height"));
                    ui.checkbox(&mut w.visible, "Visible");
                } else {
                    ui.label("Click any widget on the canvas above to edit properties.");
                }
            });

            card_frame(ui, |ui| {
                ui.heading("Convert External Skin → .pgskin");
                ui.label(
                    RichText::new("Parget runs native .pg* packages only. Convert legacy .ini or .rmskin files into .pgskin format first.")
                        .size(11.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.rainmeter_import_path)
                        .hint_text("C:\\Skins\\MySkin.ini or .rmskin")
                        .desired_width(260.0),
                );
                if ui.button("Convert to .pgskin").clicked() {
                    let path = PathBuf::from(self.rainmeter_import_path.trim());
                    let out_dir = PargetConfig::default_data_dir().join("converted");
                    let _ = std::fs::create_dir_all(&out_dir);
                    let is_rmskin = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("rmskin"));
                    if is_rmskin {
                        match import_rainmeter_rmskin(&path) {
                            Ok(items) => {
                                let mut first_out: Option<PathBuf> = None;
                                for (idx, (layout, _)) in items.iter().enumerate() {
                                    let slug = layout.name.to_ascii_lowercase().replace(' ', "-");
                                    let dest = out_dir.join(format!("{slug}.pgskin"));
                                    let id = format!("converted.{slug}-{idx}");
                                    if module_widgets::export_pgskin(&dest, &id, "1.0.0", layout)
                                        .is_ok()
                                        && first_out.is_none()
                                    {
                                        first_out = Some(dest);
                                    }
                                }
                                if let Some(first) = first_out {
                                    self.installer_report = Some(validate_package(&first));
                                    self.installer_path = Some(first);
                                    self.status_toast = Some(format!(
                                        "Converted {} skins to .pgskin in {}",
                                        items.len(),
                                        out_dir.display()
                                    ));
                                } else {
                                    self.status_toast = Some(
                                        "No convertible skin .ini entries found in archive."
                                            .to_string(),
                                    );
                                }
                            }
                            Err(e) => self.status_toast = Some(format!("Convert error: {e}")),
                        }
                    } else {
                        match std::fs::read_to_string(&path) {
                            Ok(ini) => {
                                let name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("converted");
                                let slug = name.to_ascii_lowercase().replace(' ', "-");
                                let (layout, report) = import_rainmeter_ini(name, &ini);
                                let dest = out_dir.join(format!("{slug}.pgskin"));
                                let id = format!("converted.{slug}");
                                match module_widgets::export_pgskin(&dest, &id, "1.0.0", &layout) {
                                    Ok(()) => {
                                        self.installer_report = Some(validate_package(&dest));
                                        self.installer_path = Some(dest.clone());
                                        self.status_toast = Some(format!(
                                            "Converted ({} measures, {} meters) -> {}",
                                            report.measures_parsed,
                                            report.meters_converted,
                                            dest.display()
                                        ));
                                    }
                                    Err(e) => {
                                        self.status_toast = Some(format!("Export error: {e}"))
                                    }
                                }
                            }
                            Err(e) => self.status_toast = Some(format!("Read error: {e}")),
                        }
                    }
                }
            });
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Desktop Surface & Default Widget Styling");
            let wc = &mut self.config.widgets;
            ui.checkbox(&mut wc.show_alignment_guides, "Show Alignment Guides");
            ui.checkbox(&mut wc.show_shadow, "Enable Drop Shadow");
            ui.add(
                egui::Slider::new(&mut wc.default_corner_radius, 0.0..=32.0)
                    .text("Default Corner Radius"),
            );
            ui.add(egui::Slider::new(&mut wc.default_opacity, 0.2..=1.0).text("Default Opacity"));
            ui.add(egui::Slider::new(&mut wc.border_thickness, 0.0..=6.0).text("Border Thickness"));
        });
    }
}
