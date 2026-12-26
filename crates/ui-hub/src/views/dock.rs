//! Dock view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::*;
use crate::theme::hex_color;
use egui::{Color32, CornerRadius, Stroke, Vec2};
use module_dock::TaskbarContext;
use parget_core::DockMode;

impl PargetHubApp {
    pub(crate) fn view_dock(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        card_frame(ui, |ui| {
            ui.heading("Glass Dock Magnification Preview");
            let hover_before = self.sim_cursor_dock_idx;
            let mut hovered_idx = None;
            ui.horizontal(|ui| {
                for (i, entry) in self.dock.items.iter().enumerate() {
                    let s = entry.scale.value;
                    let sz = 36.0 * s;
                    let color = hex_color(&entry.item.color_hex, accent);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(sz), egui::Sense::hover());
                    if resp.hovered() {
                        hovered_idx = Some(i as f32);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(12),
                        color.gamma_multiply(0.28),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(12),
                        Stroke::new(1.5, color),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        entry.item.label.chars().next().unwrap_or('•').to_string(),
                        egui::FontId::proportional(14.0 * s.sqrt()),
                        Color32::WHITE,
                    );
                }
            });
            if hovered_idx != hover_before {
                self.sim_cursor_dock_idx = hovered_idx;
                self.dock
                    .update_hover(hovered_idx, self.config.dock.magnification);
            }
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Mode & Safety");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.config.dock.mode,
                    DockMode::GlassDock,
                    "Glass Dock",
                );
                ui.selectable_value(
                    &mut self.config.dock.mode,
                    DockMode::ModernTaskbar,
                    "Modern Taskbar",
                );
                ui.selectable_value(
                    &mut self.config.dock.mode,
                    DockMode::TopBar,
                    "Top Status Bar",
                );
            });
            ui.add(
                egui::Slider::new(&mut self.config.dock.icon_size, 28.0..=72.0).text("Icon size"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.dock.magnification, 1.0..=2.0)
                    .text("Magnification"),
            );
            ui.checkbox(
                &mut self.config.dock.reserve_appbar_space,
                "Reserve screen space (SHAppBarMessage)",
            );
            ui.checkbox(
                &mut self.config.dock.show_twm_workspaces,
                "Show GlazeWM / Komorebi workspaces",
            );
            ui.checkbox(&mut self.dock.auto_hide, "Auto-hide behind screen edge");
            let mut hide = self.config.dock.hide_stock_taskbar;
            if ui
                .checkbox(&mut hide, "Hide stock Windows taskbar (RAII TaskbarGuard)")
                .changed()
            {
                self.config.dock.hide_stock_taskbar = hide;
                if let Err(err) = self.dock.sync_stock_taskbar_guard(hide) {
                    self.status_toast = Some(format!("Taskbar guard error: {err}"));
                }
            }
            let mat = self
                .dock
                .resolve_material(&self.config.dock, &TaskbarContext::default());
            ui.label(format!(
                "Resolved desktop material (TranslucentTB parity): {mat:?}"
            ));
            if ui.button("Apply Taskbar Accent Now").clicked() {
                match self
                    .dock
                    .apply_translucent_taskbar(&self.config.dock, &TaskbarContext::default())
                {
                    Ok(a) => self.status_toast = Some(format!("Applied accent {:?}", a.state)),
                    Err(e) => self.status_toast = Some(format!("Accent error: {e}")),
                }
            }
            ui.separator();
            ui.label("Pinned Dock Items:");
            let mut move_left: Option<String> = None;
            let mut move_right: Option<String> = None;
            let mut unpin: Option<String> = None;
            for entry in &self.dock.items {
                ui.horizontal(|ui| {
                    ui.label(format!("{} ({})", entry.item.label, entry.item.command));
                    if ui.small_button("◀").clicked() {
                        move_left = Some(entry.item.id.clone());
                    }
                    if ui.small_button("▶").clicked() {
                        move_right = Some(entry.item.id.clone());
                    }
                    if ui.small_button("Unpin").clicked() {
                        unpin = Some(entry.item.id.clone());
                    }
                });
            }
            if let Some(id) = move_left {
                self.dock.reorder_item(&id, false);
            }
            if let Some(id) = move_right {
                self.dock.reorder_item(&id, true);
            }
            if let Some(id) = unpin {
                self.dock.unpin_item(&id);
            }
            ui.horizontal(|ui| {
                ui.label("Pin:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_dock_label)
                        .hint_text("Label")
                        .desired_width(100.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_dock_cmd)
                        .hint_text("app.exe / https://")
                        .desired_width(140.0),
                );
                if ui.button("Add").clicked()
                    && !self.new_dock_label.trim().is_empty()
                    && !self.new_dock_cmd.trim().is_empty()
                {
                    let label = self.new_dock_label.trim().to_string();
                    let cmd = self.new_dock_cmd.trim().to_string();
                    self.dock.pin_item(module_dock::DockItem {
                        id: label.to_ascii_lowercase().replace(' ', "-"),
                        label,
                        command: cmd,
                        color_hex: self.config.theme.accent_hex.clone(),
                        running: false,
                        pinned: true,
                    });
                    self.new_dock_label.clear();
                    self.new_dock_cmd.clear();
                }
            });
            ui.separator();
            ui.label(format!(
                "Top Bar Slots  L: [{}]  C: [{}]  R: [{}]",
                self.top_bar.left.join(", "),
                self.top_bar.center.join(", "),
                self.top_bar.right.join(", "),
            ));
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Dock Position, Spacing & Behavior");
            let dc = &mut self.config.dock;
            egui::ComboBox::from_label("Screen Edge")
                .selected_text(format!("{:?}", dc.position))
                .show_ui(ui, |ui| {
                    for pos in [
                        parget_core::DockPosition::Bottom,
                        parget_core::DockPosition::Top,
                        parget_core::DockPosition::Left,
                        parget_core::DockPosition::Right,
                    ] {
                        ui.selectable_value(&mut dc.position, pos, format!("{pos:?}"));
                    }
                });
            ui.add(egui::Slider::new(&mut dc.icon_gap_px, 0.0..=32.0).text("Icon Gap (px)"));
            ui.add(egui::Slider::new(&mut dc.padding_px, 0.0..=32.0).text("Inner Padding (px)"));
            ui.add(egui::Slider::new(&mut dc.corner_radius, 0.0..=32.0).text("Corner Radius"));
            ui.add(egui::Slider::new(&mut dc.opacity, 0.2..=1.0).text("Opacity"));
            ui.add(
                egui::Slider::new(&mut dc.auto_hide_delay_ms, 0..=5000)
                    .text("Auto-hide Delay (ms)"),
            );
            ui.checkbox(&mut dc.show_running_dot, "Show Running Indicator Dot");
            ui.checkbox(&mut dc.show_labels_on_hover, "Show Labels on Hover");
            if ui
                .checkbox(&mut dc.hide_desktop_icons, "Hide Desktop Icons")
                .changed()
            {
                let show = !dc.hide_desktop_icons;
                let _ = win_bridge::set_desktop_icons_visible(show);
                self.status_toast = Some(if show {
                    "Desktop icons shown.".to_string()
                } else {
                    "Desktop icons hidden.".to_string()
                });
            }
        });
    }
}
