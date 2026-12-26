//! Optional Custom Start Menu Replacement & Fast Quick File Browser view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::{badge_pill, card_frame};
use crate::theme::hex_color;
use egui::{Color32, CornerRadius, Frame, RichText, ScrollArea, Stroke, Vec2};
use module_startmenu::{
    FileEntryKind, FileSortMode, remove_pin, reorder_pin, resolve_quick_folder, upsert_pin,
};
use parget_core::{
    AppListViewMode, FlyoutThemeMode, QuickFolderKind, StartMenuLayout, StartMenuPosition,
    StartPinEntry, SurfaceMaterial,
};

impl PargetHubApp {
    pub(crate) fn view_start_menu(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let accent2 = self.accent2();

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut self.config.start_menu.enabled,
                "Enable Custom Start Menu",
            );
            ui.checkbox(
                &mut self.config.start_menu.replace_win_key,
                "Replace Win Key (optional opt-in)",
            );
            if ui.button("Open Overlay (Ctrl+Shift+Space)").clicked() {
                self.start_menu.open = true;
            }
            badge_pill(
                ui,
                &format!("Layout: {:?}", self.config.start_menu.layout),
                accent,
            );
            badge_pill(
                ui,
                if self.config.start_menu.replace_win_key {
                    "Win-Key Hook: Active (Opt-in)"
                } else {
                    "Win-Key Hook: Safe Off"
                },
                if self.config.start_menu.replace_win_key {
                    Color32::from_rgb(251, 191, 36)
                } else {
                    Color32::from_rgb(52, 211, 153)
                },
            );
        });
        ui.add_space(6.0);

        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.heading("Layout & Placement");
                let cfg = &mut self.config.start_menu;
                egui::ComboBox::from_label("Menu Layout")
                    .selected_text(format!("{:?}", cfg.layout))
                    .show_ui(ui, |ui| {
                        for layout in [
                            StartMenuLayout::ModernGrid,
                            StartMenuLayout::DualPaneClassic,
                            StartMenuLayout::CompactGlass,
                            StartMenuLayout::LauncherFirst,
                        ] {
                            ui.selectable_value(&mut cfg.layout, layout, format!("{layout:?}"));
                        }
                    });
                egui::ComboBox::from_label("All Apps View")
                    .selected_text(format!("{:?}", cfg.app_view_mode))
                    .show_ui(ui, |ui| {
                        for mode in [
                            AppListViewMode::Grid,
                            AppListViewMode::List,
                            AppListViewMode::Category,
                        ] {
                            ui.selectable_value(&mut cfg.app_view_mode, mode, format!("{mode:?}"));
                        }
                    });
                egui::ComboBox::from_label("Anchor Position")
                    .selected_text(format!("{:?}", cfg.position))
                    .show_ui(ui, |ui| {
                        for pos in [
                            StartMenuPosition::Left,
                            StartMenuPosition::Center,
                            StartMenuPosition::Right,
                            StartMenuPosition::Custom,
                        ] {
                            ui.selectable_value(&mut cfg.position, pos, format!("{pos:?}"));
                        }
                    });
                egui::ComboBox::from_label("Surface Material")
                    .selected_text(format!("{:?}", cfg.material))
                    .show_ui(ui, |ui| {
                        for mat in [
                            SurfaceMaterial::Transparent,
                            SurfaceMaterial::Blur,
                            SurfaceMaterial::Acrylic,
                            SurfaceMaterial::Mica,
                            SurfaceMaterial::Solid,
                        ] {
                            ui.selectable_value(&mut cfg.material, mat, format!("{mat:?}"));
                        }
                    });
                egui::ComboBox::from_label("Theme Mode")
                    .selected_text(format!("{:?}", cfg.theme_mode))
                    .show_ui(ui, |ui| {
                        for tm in [
                            FlyoutThemeMode::System,
                            FlyoutThemeMode::Dark,
                            FlyoutThemeMode::Light,
                        ] {
                            ui.selectable_value(&mut cfg.theme_mode, tm, format!("{tm:?}"));
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label("Hotkey:");
                    ui.text_edit_singleline(&mut cfg.shortcut);
                });
                ui.horizontal(|ui| {
                    ui.label("Profile Name:");
                    ui.text_edit_singleline(&mut cfg.user_display_name);
                });
                ui.add(egui::Slider::new(&mut cfg.width_px, 420.0..=1100.0).text("Width (px)"));
                ui.add(egui::Slider::new(&mut cfg.height_px, 400.0..=860.0).text("Height (px)"));
                ui.add(egui::Slider::new(&mut cfg.edge_margin_px, 0.0..=80.0).text("Margin (px)"));
                ui.add(egui::Slider::new(&mut cfg.grid_columns, 3..=10).text("Pinned Columns"));
                ui.add(
                    egui::Slider::new(&mut cfg.icon_size_px, 24.0..=64.0).text("Icon Size (px)"),
                );
                ui.checkbox(&mut cfg.blur_enabled, "Enable Backdrop Blur");
                ui.add(egui::Slider::new(&mut cfg.opacity, 0.3..=1.0).text("Opacity"));
                ui.add(egui::Slider::new(&mut cfg.corner_radius, 0.0..=28.0).text("Corner Radius"));
                ui.checkbox(&mut cfg.accent_bar, "Show Accent Top Bar");
            });

            card_frame(ui, |ui| {
                ui.set_min_width(300.0);
                ui.heading("Visibility & Quick Folders");
                let cfg = &mut self.config.start_menu;
                ui.checkbox(&mut cfg.show_search_bar, "Show Search Bar");
                ui.checkbox(&mut cfg.show_user_profile, "Show User Profile Strip");
                ui.checkbox(&mut cfg.show_recommended, "Show Recommended / Recent");
                ui.checkbox(&mut cfg.show_quick_folders, "Show Quick User Folders");
                ui.checkbox(&mut cfg.show_power_controls, "Show Power Strip");
                ui.checkbox(&mut cfg.show_color_tags, "Show Color Tags Bar");
                ui.checkbox(&mut cfg.show_file_preview_pane, "Show Quick Look Preview");
                if ui
                    .checkbox(&mut cfg.dual_pane_files, "Dual-Pane Quick File Browser")
                    .changed()
                {
                    self.start_menu
                        .browser
                        .set_dual_pane(cfg.dual_pane_files, cfg.show_hidden_files);
                }
                ui.checkbox(&mut cfg.show_hidden_files, "Show Hidden Dotfiles");
                ui.separator();
                ui.label(RichText::new("Quick User Folders").strong());
                ui.horizontal_wrapped(|ui| {
                    for folder in QuickFolderKind::ALL {
                        let mut active = cfg.enabled_quick_folders.contains(&folder);
                        if ui.checkbox(&mut active, folder.label()).changed() {
                            if active && !cfg.enabled_quick_folders.contains(&folder) {
                                cfg.enabled_quick_folders.push(folder);
                            } else if !active {
                                cfg.enabled_quick_folders.retain(|f| *f != folder);
                            }
                        }
                    }
                });
            });
        });

        ui.add_space(10.0);

        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Live Start Menu Preview");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let files_mode = self.start_menu.files_mode;
                    if ui.selectable_label(files_mode, "Quick Files").clicked() {
                        self.start_menu.files_mode = true;
                    }
                    if ui.selectable_label(!files_mode, "Apps & Pins").clicked() {
                        self.start_menu.files_mode = false;
                    }
                });
            });
            self.render_start_menu_surface(ui, false);
        });

        ui.add_space(10.0);

        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.set_min_width(360.0);
                ui.heading("Pinned Apps & Groups");
                ui.horizontal(|ui| {
                    ui.label("Label:");
                    ui.text_edit_singleline(&mut self.new_pin_label);
                });
                ui.horizontal(|ui| {
                    ui.label("Cmd:");
                    ui.text_edit_singleline(&mut self.new_pin_cmd);
                });
                ui.horizontal(|ui| {
                    ui.label("Group:");
                    ui.text_edit_singleline(&mut self.new_pin_group);
                    if ui.button("Add Pin").clicked() && !self.new_pin_label.trim().is_empty() {
                        let label = self.new_pin_label.trim().to_string();
                        let id = label.to_lowercase().replace(' ', "-");
                        upsert_pin(
                            &mut self.config.start_menu,
                            StartPinEntry {
                                id,
                                label,
                                command: if self.new_pin_cmd.trim().is_empty() {
                                    "explorer.exe".to_string()
                                } else {
                                    self.new_pin_cmd.trim().to_string()
                                },
                                group: if self.new_pin_group.trim().is_empty() {
                                    "Pinned".to_string()
                                } else {
                                    self.new_pin_group.trim().to_string()
                                },
                                color_hex: self.config.theme.accent_hex.clone(),
                                tag_id: None,
                                is_folder: false,
                            },
                        );
                        self.new_pin_label.clear();
                        self.new_pin_cmd.clear();
                    }
                });
                ui.separator();
                let mut move_req: Option<(String, bool)> = None;
                let mut del_id: Option<String> = None;
                let mut tag_cycle: Option<(String, Option<String>)> = None;
                let tags_snapshot = self.config.start_menu.color_tags.clone();
                let pin_count = self.config.start_menu.pins.len();
                for (idx, pin) in self.config.start_menu.pins.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let chip = hex_color(&pin.color_hex, accent);
                        ui.label(RichText::new("●").color(chip));
                        ui.label(RichText::new(&pin.label).strong());
                        badge_pill(ui, &pin.group, accent2);
                        if !tags_snapshot.is_empty() {
                            let cur_tag_label = pin
                                .tag_id
                                .as_deref()
                                .and_then(|id| tags_snapshot.iter().find(|t| t.id == id))
                                .map_or("No Tag", |t| t.name.as_str());
                            if ui.small_button(cur_tag_label).clicked() {
                                let next_tag = match pin.tag_id.as_deref() {
                                    None => Some(tags_snapshot[0].id.clone()),
                                    Some(cur) => {
                                        let pos = tags_snapshot.iter().position(|t| t.id == cur);
                                        match pos {
                                            Some(p) if p + 1 < tags_snapshot.len() => {
                                                Some(tags_snapshot[p + 1].id.clone())
                                            }
                                            _ => None,
                                        }
                                    }
                                };
                                tag_cycle = Some((pin.id.clone(), next_tag));
                            }
                        }
                        if idx > 0 && ui.small_button("↑").clicked() {
                            move_req = Some((pin.id.clone(), false));
                        }
                        if idx + 1 < pin_count && ui.small_button("↓").clicked() {
                            move_req = Some((pin.id.clone(), true));
                        }
                        if ui.small_button("✕").clicked() {
                            del_id = Some(pin.id.clone());
                        }
                    });
                }
                if let Some((id, right)) = move_req {
                    reorder_pin(&mut self.config.start_menu, &id, right);
                }
                if let Some(id) = del_id {
                    remove_pin(&mut self.config.start_menu, &id);
                }
                if let Some((pin_id, next_tag)) = tag_cycle
                    && let Some(p) = self
                        .config
                        .start_menu
                        .pins
                        .iter_mut()
                        .find(|p| p.id == pin_id)
                {
                    p.tag_id = next_tag;
                }
            });

            card_frame(ui, |ui| {
                ui.set_min_width(280.0);
                ui.heading("Renameable Color Tags");
                ui.label(
                    RichText::new("Rename tags freely and filter pinned items by tag color.")
                        .size(11.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                if ui
                    .selectable_label(self.start_menu.active_tag_filter.is_none(), "All Tags")
                    .clicked()
                {
                    self.start_menu.active_tag_filter = None;
                }
                for tag in &mut self.config.start_menu.color_tags {
                    let col = hex_color(&tag.color_hex, accent);
                    ui.horizontal(|ui| {
                        let is_selected =
                            self.start_menu.active_tag_filter.as_deref() == Some(tag.id.as_str());
                        if ui
                            .selectable_label(is_selected, RichText::new("●").color(col).size(16.0))
                            .clicked()
                        {
                            self.start_menu.active_tag_filter = if is_selected {
                                None
                            } else {
                                Some(tag.id.clone())
                            };
                        }
                        ui.add(egui::TextEdit::singleline(&mut tag.name).desired_width(120.0));
                        ui.add(egui::TextEdit::singleline(&mut tag.color_hex).desired_width(72.0));
                    });
                }
            });
        });
    }

    /// Renders the interactive Start Menu surface (inline preview or floating overlay).
    pub(crate) fn render_start_menu_surface(&mut self, ui: &mut egui::Ui, is_overlay: bool) {
        let cfg = self.config.start_menu.clone();
        let accent = self.accent();
        let is_light =
            cfg.theme_mode == FlyoutThemeMode::Light && !self.config.accessibility.high_contrast;
        let alpha = (cfg.opacity.clamp(0.3, 1.0) * 255.0).round() as u8;
        let fill = if self.config.accessibility.high_contrast {
            Color32::from_rgb(10, 14, 24)
        } else if is_light {
            Color32::from_rgba_unmultiplied(244, 247, 252, alpha)
        } else {
            Color32::from_rgba_unmultiplied(18, 24, 38, alpha)
        };
        let preview_w = if is_overlay {
            cfg.width_px.clamp(420.0, 920.0)
        } else {
            ui.available_width().min(cfg.width_px.max(520.0))
        };

        Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, accent.gamma_multiply(0.45)))
            .corner_radius(CornerRadius::same(
                cfg.corner_radius.round().clamp(0.0, 28.0) as u8,
            ))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.set_width((preview_w - 28.0).max(320.0));

                if cfg.accent_bar {
                    let (bar_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 3.0),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(bar_rect, CornerRadius::same(2), accent);
                    ui.add_space(6.0);
                }

                if cfg.show_user_profile {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("◈").color(accent).strong());
                        ui.label(RichText::new(&cfg.user_display_name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .selectable_label(self.start_menu.files_mode, "Quick Files")
                                .clicked()
                            {
                                self.start_menu.files_mode = true;
                            }
                            if ui
                                .selectable_label(!self.start_menu.files_mode, "Apps & Pins")
                                .clicked()
                            {
                                self.start_menu.files_mode = false;
                            }
                        });
                    });
                    ui.add_space(4.0);
                }

                if cfg.show_search_bar {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("⌕").color(accent).size(16.0));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.start_menu.search_query)
                                .hint_text("Search apps, pins, tags, or quick files…")
                                .desired_width((ui.available_width() - 32.0).max(160.0)),
                        );
                    });
                    ui.add_space(6.0);
                }

                if self.start_menu.files_mode {
                    self.render_quick_file_browser(ui, &cfg);
                } else {
                    self.render_start_menu_apps(ui, &cfg);
                }

                if cfg.show_power_controls || cfg.show_quick_folders {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if cfg.show_quick_folders {
                            for folder in &cfg.enabled_quick_folders {
                                if ui.small_button(folder.label()).clicked() {
                                    let p = resolve_quick_folder(*folder);
                                    self.start_menu
                                        .browser
                                        .active_tab_mut()
                                        .navigate(p.clone(), cfg.show_hidden_files);
                                    self.start_menu.files_mode = true;
                                    self.status_toast =
                                        Some(format!("Quick Folder: {}", p.display()));
                                }
                            }
                        }
                        if cfg.show_power_controls {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Power Flyout").clicked() {
                                        self.power_flyout.show(&self.config.power_flyout);
                                    }
                                    if ui.small_button("Lock").clicked() {
                                        let _ = win_bridge::lock_workstation();
                                        self.status_toast = Some("Workstation locked.".to_string());
                                    }
                                },
                            );
                        }
                    });
                }
            });
    }

    fn render_start_menu_apps(&mut self, ui: &mut egui::Ui, cfg: &parget_core::StartMenuConfig) {
        let accent = self.accent();
        let groups = self.start_menu.grouped_pins(cfg);

        if cfg.show_color_tags && !cfg.color_tags.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for tag in &cfg.color_tags {
                    let col = hex_color(&tag.color_hex, accent);
                    let active =
                        self.start_menu.active_tag_filter.as_deref() == Some(tag.id.as_str());
                    if ui
                        .selectable_label(
                            active,
                            RichText::new(format!("● {}", tag.name)).color(col),
                        )
                        .clicked()
                    {
                        self.start_menu.active_tag_filter =
                            if active { None } else { Some(tag.id.clone()) };
                    }
                }
            });
            ui.add_space(4.0);
        }

        let mut toast_out = None;
        let draw_pins = |ui: &mut egui::Ui, toast: &mut Option<String>| {
            if groups.is_empty() {
                ui.label(
                    RichText::new("No pinned items match the current search/tag filter.")
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                return;
            }
            for (group_name, pins) in &groups {
                ui.label(
                    RichText::new(group_name)
                        .size(11.5)
                        .strong()
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                match cfg.app_view_mode {
                    AppListViewMode::List => {
                        for pin in pins {
                            if ui
                                .button(format!("{}   ({})", pin.label, pin.command))
                                .clicked()
                            {
                                let _ = win_bridge::shell_open(&pin.command);
                                *toast = Some(format!("Launched {}", pin.label));
                            }
                        }
                    }
                    AppListViewMode::Grid | AppListViewMode::Category => {
                        let cols = usize::from(cfg.grid_columns.max(2));
                        for chunk in pins.chunks(cols) {
                            ui.horizontal(|ui| {
                                for pin in chunk {
                                    let btn_size = Vec2::new(
                                        (cfg.icon_size_px * 2.1).clamp(72.0, 118.0),
                                        (cfg.icon_size_px * 1.35).clamp(44.0, 78.0),
                                    );
                                    let tag_col = pin
                                        .tag_id
                                        .as_deref()
                                        .and_then(|id| cfg.color_tags.iter().find(|t| t.id == id))
                                        .map(|t| hex_color(&t.color_hex, accent));
                                    let resp = ui.add_sized(
                                        btn_size,
                                        egui::Button::new(RichText::new(&pin.label).size(12.0)),
                                    );
                                    if let Some(c) = tag_col {
                                        ui.painter().circle_filled(
                                            egui::pos2(
                                                resp.rect.right() - 8.0,
                                                resp.rect.top() + 8.0,
                                            ),
                                            4.0,
                                            c,
                                        );
                                    }
                                    if resp.clicked() {
                                        let _ = win_bridge::shell_open(&pin.command);
                                        *toast = Some(format!("Launched {}", pin.label));
                                    }
                                }
                            });
                        }
                    }
                }
                ui.add_space(4.0);
            }
        };

        if cfg.layout == StartMenuLayout::DualPaneClassic {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_min_width(280.0);
                    draw_pins(ui, &mut toast_out);
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(RichText::new("Quick Places").strong());
                    for folder in &cfg.enabled_quick_folders {
                        if ui.button(format!("📁 {}", folder.label())).clicked() {
                            let p = resolve_quick_folder(*folder);
                            self.start_menu
                                .browser
                                .active_tab_mut()
                                .navigate(p, cfg.show_hidden_files);
                            self.start_menu.files_mode = true;
                        }
                    }
                    if cfg.show_recommended {
                        ui.separator();
                        ui.label(RichText::new("Recommended").strong());
                        ui.label("• config.toml");
                        ui.label("• aurora-mesh.wgsl");
                    }
                });
            });
        } else {
            draw_pins(ui, &mut toast_out);
            if cfg.show_recommended && cfg.layout != StartMenuLayout::CompactGlass {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Recent:")
                            .size(11.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    badge_pill(ui, "config.toml", accent);
                    badge_pill(ui, "aurora-mesh.wgsl", self.accent2());
                });
            }
        }

        if let Some(t) = toast_out {
            self.status_toast = Some(t);
        }
    }

    fn render_quick_file_browser(&mut self, ui: &mut egui::Ui, cfg: &parget_core::StartMenuConfig) {
        let accent = self.accent();
        let show_hidden = cfg.show_hidden_files;

        ui.horizontal_wrapped(|ui| {
            let tab_count = self.start_menu.browser.tabs.len();
            let active_idx = self.start_menu.browser.active_tab;
            let mut select_tab = None;
            let mut close_tab = None;
            for (i, tab) in self.start_menu.browser.tabs.iter().enumerate() {
                let title = tab
                    .current_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("/")
                    .to_string();
                if ui.selectable_label(i == active_idx, title).clicked() {
                    select_tab = Some(i);
                }
                if tab_count > 1 && ui.small_button("×").clicked() {
                    close_tab = Some(i);
                }
            }
            if let Some(i) = select_tab {
                self.start_menu.browser.active_tab = i;
            }
            if let Some(i) = close_tab {
                self.start_menu.browser.close_tab(i);
            }
            if ui.small_button("+ Tab").clicked() {
                let cur = self
                    .start_menu
                    .browser
                    .active_tab_mut()
                    .current_path
                    .clone();
                self.start_menu.browser.new_tab(cur, show_hidden);
            }
            let mut dual = self.start_menu.browser.secondary_pane.is_some();
            if ui.checkbox(&mut dual, "Dual Pane").changed() {
                self.start_menu.browser.set_dual_pane(dual, show_hidden);
                self.config.start_menu.dual_pane_files = dual;
            }
        });

        ui.horizontal(|ui| {
            if ui.small_button("◀").clicked() {
                self.start_menu
                    .browser
                    .active_tab_mut()
                    .go_back(show_hidden);
            }
            if ui.small_button("▶").clicked() {
                self.start_menu
                    .browser
                    .active_tab_mut()
                    .go_forward(show_hidden);
            }
            if ui.small_button("▲").clicked() {
                self.start_menu.browser.active_tab_mut().go_up(show_hidden);
            }
            let cur_path = self
                .start_menu
                .browser
                .active_tab_mut()
                .current_path
                .display()
                .to_string();
            ui.label(RichText::new(cur_path).monospace().size(11.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("↻").clicked() {
                    self.start_menu
                        .browser
                        .active_tab_mut()
                        .refresh(show_hidden);
                }
                let old_sort = self.start_menu.browser.active_tab_mut().sort;
                let mut sort = old_sort;
                egui::ComboBox::from_id_salt("sm_browser_sort")
                    .selected_text(format!("{sort:?}"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut sort, FileSortMode::Name, "Name");
                        ui.selectable_value(&mut sort, FileSortMode::Size, "Size");
                        ui.selectable_value(&mut sort, FileSortMode::Extension, "Extension");
                    });
                if sort != old_sort {
                    let tab = self.start_menu.browser.active_tab_mut();
                    tab.sort = sort;
                    tab.sort_entries();
                }
                ui.add(
                    egui::TextEdit::singleline(
                        &mut self.start_menu.browser.active_tab_mut().filter,
                    )
                    .hint_text("Filter…")
                    .desired_width(110.0),
                );
            });
        });
        ui.separator();

        ui.horizontal_top(|ui| {
            let entries: Vec<_> = self
                .start_menu
                .browser
                .active_tab_mut()
                .filtered_entries()
                .into_iter()
                .cloned()
                .collect();
            let mut clicked_nav = None;
            let mut clicked_preview = None;
            ScrollArea::vertical()
                .id_salt("sm_browser_list")
                .max_height(210.0)
                .show(ui, |ui| {
                    ui.set_min_width(if self.start_menu.browser.secondary_pane.is_some() {
                        220.0
                    } else {
                        300.0
                    });
                    for entry in entries.iter().take(80) {
                        let icon = match entry.kind {
                            FileEntryKind::Directory => "📁",
                            FileEntryKind::Archive => "📦",
                            FileEntryKind::File => "📄",
                        };
                        if ui.button(format!("{icon}  {}", entry.name)).clicked() {
                            match entry.kind {
                                FileEntryKind::Directory => {
                                    clicked_nav = Some(entry.path.clone());
                                }
                                FileEntryKind::Archive => {
                                    clicked_preview = Some(entry.path.clone());
                                    clicked_nav = Some(entry.path.clone());
                                }
                                FileEntryKind::File => {
                                    clicked_preview = Some(entry.path.clone());
                                }
                            }
                        }
                    }
                    if entries.is_empty() {
                        ui.label(
                            RichText::new("Folder is empty or filtered out.")
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                    }
                });

            if let Some(p) = clicked_nav {
                self.start_menu
                    .browser
                    .active_tab_mut()
                    .navigate(p, show_hidden);
            }
            if let Some(p) = clicked_preview {
                self.start_menu.browser.preview_item(&p);
            }

            if self.start_menu.browser.secondary_pane.is_some() {
                ui.separator();
                let mut b_nav = None;
                let mut b_preview = None;
                if let Some(ref mut sec) = self.start_menu.browser.secondary_pane {
                    let b_entries: Vec<_> = sec.filtered_entries().into_iter().cloned().collect();
                    let b_title = sec
                        .current_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("/")
                        .to_string();
                    ScrollArea::vertical()
                        .id_salt("sm_browser_pane_b")
                        .max_height(210.0)
                        .show(ui, |ui| {
                            ui.set_min_width(170.0);
                            ui.horizontal(|ui| {
                                if ui.small_button("▲").clicked() {
                                    sec.go_up(show_hidden);
                                }
                                ui.label(RichText::new(b_title).strong().color(accent));
                            });
                            for e in b_entries.iter().take(40) {
                                let icon = match e.kind {
                                    FileEntryKind::Directory => "📁",
                                    FileEntryKind::Archive => "📦",
                                    FileEntryKind::File => "📄",
                                };
                                if ui.small_button(format!("{icon} {}", e.name)).clicked() {
                                    if matches!(
                                        e.kind,
                                        FileEntryKind::Directory | FileEntryKind::Archive
                                    ) {
                                        b_nav = Some(e.path.clone());
                                    } else {
                                        b_preview = Some(e.path.clone());
                                    }
                                }
                            }
                        });
                    if let Some(d) = b_nav {
                        sec.navigate(d, show_hidden);
                    }
                }
                if let Some(p) = b_preview {
                    self.start_menu.browser.preview_item(&p);
                }
            }

            if cfg.show_file_preview_pane {
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_min_width(175.0);
                    ui.label(RichText::new("Quick Look").strong().color(accent));
                    if let Some(ref ql) = self.start_menu.browser.quick_look {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&ql.title).strong());
                            badge_pill(ui, &ql.badge, accent);
                        });
                        ui.label(
                            RichText::new(&ql.size_label)
                                .size(11.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                        ScrollArea::vertical()
                            .id_salt("sm_quick_look")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(&ql.snippet).monospace().size(10.5));
                            });
                    } else {
                        ui.label(
                            RichText::new("Click any file or .zip/.pg* archive to preview.")
                                .size(11.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                        );
                    }
                });
            }
        });
    }
}
