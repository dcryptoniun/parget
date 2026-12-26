//! Island view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::{Color32, CornerRadius, Stroke, Vec2};
use module_island::{IslandModule, IslandState};
use parget_core::IslandMode;

impl PargetHubApp {
    pub(crate) fn view_island(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        card_frame(ui, |ui| {
            ui.heading("Live Island Preview");
            ui.horizontal(|ui| {
                if ui.button("Hidden").clicked() {
                    self.island.set_state(IslandState::Hidden);
                }
                if ui.button("Compact Pill").clicked() {
                    self.island.set_state(IslandState::CompactPill);
                }
                if ui.button("Expanded Card").clicked() {
                    self.island.set_state(IslandState::ExpandedCard);
                }
                if ui.button("Thin Line").clicked() {
                    self.island.set_state(IslandState::ThinLine);
                }
                if ui.button("Volume HUD").clicked() {
                    self.island.show_hud("Volume", 0.72, false);
                }
                if ui.button("Brightness").clicked() {
                    self.island.show_hud("Brightness", 0.85, false);
                }
                if ui.button("Mic").clicked() {
                    self.island.show_hud("Microphone", 0.0, true);
                }
                if ui.button("Bluetooth").clicked() {
                    self.island.show_hud("Bluetooth", 0.90, false);
                }
            });
            ui.add_space(8.0);
            let w = self.island.size.x.value;
            let h = self.island.size.y.value;
            let r = self.island.radius.value.round() as u8;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(w.max(80.0), h.max(8.0)), egui::Sense::hover());
            self.island.hovered = resp.hovered();
            ui.painter()
                .rect_filled(rect, CornerRadius::same(r), Color32::from_rgb(10, 12, 20));
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(r),
                Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
            let label = match self.island.state {
                IslandState::Hidden => "",
                IslandState::ThinLine => "────────",
                IslandState::CompactPill => "♫ Midnight Shader  ·  01:24",
                IslandState::ExpandedCard => {
                    if let Some(ref hud) = self.island.hud {
                        &format!(
                            "{}  {}{:.0}%",
                            hud.label,
                            if hud.muted { "MUTED · " } else { "" },
                            hud.value * 100.0
                        )
                    } else {
                        "♫ Midnight Shader — GerStudio  |  Pomodoro ready"
                    }
                }
            };
            if !label.is_empty() {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    Color32::WHITE,
                );
            }
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            card_frame(ui, |ui| {
                ui.heading("Modules");
                ui.checkbox(&mut self.config.island.oled_auto_hide, "OLED auto-hide");
                ui.checkbox(
                    &mut self.config.island.thin_line_on_maximized,
                    "Thin line on maximized",
                );
                ui.checkbox(&mut self.config.island.module_media, "Media + Visualizer");
                ui.checkbox(
                    &mut self.config.island.module_notifications,
                    "WinRT Notifications (sparse MSIX)",
                );
                ui.checkbox(
                    &mut self.config.island.module_hud,
                    "Volume / Brightness / Mic HUD",
                );
                ui.checkbox(
                    &mut self.config.island.module_clipboard,
                    "Clipboard History",
                );
                ui.checkbox(&mut self.config.island.module_file_shelf, "File Shelf");
                ui.checkbox(&mut self.config.island.module_pomodoro, "Pomodoro Timer");
                ui.checkbox(&mut self.config.island.module_notes, "Quick Notes");
                egui::ComboBox::from_label("Resting mode")
                    .selected_text(format!("{:?}", self.config.island.mode))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.config.island.mode,
                            IslandMode::Hidden,
                            "Hidden",
                        );
                        ui.selectable_value(
                            &mut self.config.island.mode,
                            IslandMode::Compact,
                            "Compact",
                        );
                        ui.selectable_value(
                            &mut self.config.island.mode,
                            IslandMode::ThinLine,
                            "Thin Line",
                        );
                    });
            });

            card_frame(ui, |ui| {
                ui.heading("Pomodoro, Notes & Clipboard");
                ui.label(format!(
                    "{} ({})",
                    self.island.pomodoro.formatted_remaining(),
                    if self.island.pomodoro.is_focus_phase {
                        "Focus"
                    } else {
                        "Break"
                    }
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.island.pomodoro.running {
                            "Pause"
                        } else {
                            "Start"
                        })
                        .clicked()
                    {
                        self.island.pomodoro.running = !self.island.pomodoro.running;
                        self.island.active_module = IslandModule::Pomodoro;
                    }
                    if ui.button("Reset").clicked() {
                        self.island.pomodoro.reset();
                    }
                });
                ui.separator();
                ui.label("Multi-Notes:");
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.island_note_draft);
                    if ui.button("Add Note").clicked() {
                        let txt = self.island_note_draft.clone();
                        self.island.add_note(txt);
                        self.island_note_draft.clear();
                    }
                });
                let mut remove_note_idx = None;
                for (i, n) in self.island.notes.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("• {n}"));
                        if ui.small_button("×").clicked() {
                            remove_note_idx = Some(i);
                        }
                    });
                }
                if let Some(idx) = remove_note_idx {
                    self.island.remove_note(idx);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Clipboard:");
                    ui.text_edit_singleline(&mut self.island_clip_search);
                });
                let mut toggle_pin: Option<String> = None;
                let hits: Vec<String> = self
                    .island
                    .search_clipboard(&self.island_clip_search)
                    .into_iter()
                    .take(4)
                    .map(str::to_string)
                    .collect();
                for entry in hits {
                    let is_pinned = self.island.pinned_clipboard.contains(&entry);
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(if is_pinned { "Unpin" } else { "Pin" })
                            .clicked()
                        {
                            toggle_pin = Some(entry.clone());
                        }
                        ui.label(entry);
                    });
                }
                if let Some(e) = toggle_pin {
                    self.island.toggle_pin_clipboard(&e);
                }
                ui.label(format!(
                    "Notifications: {}  |  Clipboard: {} ({} pinned)  |  Shelf: {}",
                    self.island.notifications.len(),
                    self.island.clipboard_history.len(),
                    self.island.pinned_clipboard.len(),
                    self.island.file_shelf.len()
                ));
                ui.horizontal(|ui| {
                    if ui.button("Clear Notifs").clicked() {
                        self.island.clear_notifications();
                    }
                    if ui.button("Clear Unpinned").clicked() {
                        self.island.clear_clipboard();
                    }
                    if ui.button("Clear Shelf").clicked() {
                        self.island.clear_shelf();
                    }
                });
            });
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Island Geometry & Appearance");
            let ic = &mut self.config.island;
            egui::ComboBox::from_label("Position")
                .selected_text(format!("{:?}", ic.position))
                .show_ui(ui, |ui| {
                    for pos in [
                        parget_core::IslandPosition::TopCenter,
                        parget_core::IslandPosition::TopLeft,
                        parget_core::IslandPosition::TopRight,
                        parget_core::IslandPosition::BottomCenter,
                    ] {
                        ui.selectable_value(&mut ic.position, pos, format!("{pos:?}"));
                    }
                });
            ui.add(egui::Slider::new(&mut ic.width_scale, 0.75..=1.5).text("Width Scale"));
            ui.add(egui::Slider::new(&mut ic.height_scale, 0.75..=1.5).text("Height Scale"));
            ui.add(egui::Slider::new(&mut ic.corner_radius, 4.0..=32.0).text("Corner Radius"));
            ui.add(egui::Slider::new(&mut ic.opacity, 0.3..=1.0).text("Opacity"));
            ui.checkbox(&mut ic.show_visualizer, "Show Live Audio Visualizer");
            ui.checkbox(&mut ic.show_clock_when_idle, "Show Clock When Idle");
        });
    }
}
