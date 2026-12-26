//! Power Menu Flyout & System Indicator Flyouts view for Parget Control Hub.

use crate::app::PargetHubApp;
use crate::components::{badge_pill, card_frame};
use egui::{Color32, CornerRadius, Frame, RichText, Stroke};
use module_flyouts::{
    IndicatorBanner, IndicatorKind, PowerActivateOutcome, RepeatMode, compute_surface_alpha,
    reorder_action, toggle_action_hidden, visible_actions,
};
use parget_core::{
    AppFilterMode, FlyoutLayout, FlyoutPosition, FlyoutThemeMode, IndicatorPosition, PowerAction,
    SurfaceMaterial,
};

impl PargetHubApp {
    pub(crate) fn view_flyouts(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let accent2 = self.accent2();

        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.config.power_flyout.enabled, "Power Menu Flyout");
            ui.checkbox(
                &mut self.config.indicator_flyouts.enabled,
                "System Indicator Flyouts",
            );
            if ui.button("Open Power Flyout (Alt+Q)").clicked() {
                self.power_flyout.show(&self.config.power_flyout);
            }
            let alpha = compute_surface_alpha(
                self.config.power_flyout.transparency,
                self.config.power_flyout.blur_enabled,
                self.config.accessibility.high_contrast,
            );
            badge_pill(ui, &format!("Computed Surface α: {alpha:.2}"), accent);
            badge_pill(
                ui,
                if self.config.power_flyout.keep_loaded {
                    "Memory: Pre-warmed"
                } else {
                    "Memory: On-Demand"
                },
                accent2,
            );
        });
        ui.add_space(6.0);

        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.heading("Power Menu Appearance & Shortcuts");
                let pf = &mut self.config.power_flyout;
                egui::ComboBox::from_label("Screen Position")
                    .selected_text(format!("{:?}", pf.position))
                    .show_ui(ui, |ui| {
                        for pos in [
                            FlyoutPosition::Center,
                            FlyoutPosition::Top,
                            FlyoutPosition::Bottom,
                            FlyoutPosition::Left,
                            FlyoutPosition::Right,
                        ] {
                            ui.selectable_value(&mut pf.position, pos, format!("{pos:?}"));
                        }
                    });
                egui::ComboBox::from_label("Flyout Layout")
                    .selected_text(format!("{:?}", pf.layout))
                    .show_ui(ui, |ui| {
                        for lay in [
                            FlyoutLayout::CompactBar,
                            FlyoutLayout::Cards,
                            FlyoutLayout::Grid,
                            FlyoutLayout::VerticalRail,
                        ] {
                            ui.selectable_value(&mut pf.layout, lay, format!("{lay:?}"));
                        }
                    });
                egui::ComboBox::from_label("Theme Mode")
                    .selected_text(format!("{:?}", pf.theme_mode))
                    .show_ui(ui, |ui| {
                        for tm in [
                            FlyoutThemeMode::System,
                            FlyoutThemeMode::Dark,
                            FlyoutThemeMode::Light,
                        ] {
                            ui.selectable_value(&mut pf.theme_mode, tm, format!("{tm:?}"));
                        }
                    });
                egui::ComboBox::from_label("Surface Material")
                    .selected_text(format!("{:?}", pf.material))
                    .show_ui(ui, |ui| {
                        for mat in [
                            SurfaceMaterial::Transparent,
                            SurfaceMaterial::Blur,
                            SurfaceMaterial::Acrylic,
                            SurfaceMaterial::Mica,
                            SurfaceMaterial::Solid,
                        ] {
                            ui.selectable_value(&mut pf.material, mat, format!("{mat:?}"));
                        }
                    });
                egui::ComboBox::from_label("Default Focus")
                    .selected_text(pf.default_action.label())
                    .show_ui(ui, |ui| {
                        for act in PowerAction::ALL {
                            ui.selectable_value(&mut pf.default_action, act, act.label());
                        }
                    });
                ui.add(egui::Slider::new(&mut pf.transparency, 0.0..=1.0).text("Transparency"));
                ui.checkbox(&mut pf.blur_enabled, "Enable Backdrop Blur (independent)");
                ui.add(egui::Slider::new(&mut pf.size_scale, 0.75..=1.6).text("Menu Scale"));
                ui.add(egui::Slider::new(&mut pf.edge_margin_px, 0.0..=120.0).text("Edge Margin"));
                ui.add(egui::Slider::new(&mut pf.corner_radius, 0.0..=28.0).text("Corner Radius"));
                ui.checkbox(&mut pf.show_labels, "Show Action Labels");
                ui.checkbox(&mut pf.show_shortcuts_hint, "Show Arrow/Enter/Esc Hints");
                ui.checkbox(&mut pf.show_accent_indicator, "Highlight Accent Ring");
                ui.checkbox(&mut pf.animate, "Enable Spring Animations");
                ui.checkbox(
                    &mut pf.preview_only,
                    "Preview-only Safe Mode (no real power actions)",
                );
                if ui
                    .checkbox(
                        &mut pf.keep_loaded,
                        "Extra Responsiveness (keep pre-warmed in RAM)",
                    )
                    .changed()
                {
                    self.power_flyout.sync_lifecycle(pf);
                }
                ui.horizontal(|ui| {
                    ui.label("Shortcut:");
                    ui.text_edit_singleline(&mut pf.shortcut);
                });
                ui.checkbox(&mut pf.copilot_key_enabled, "Copilot Key / Win+C Routing Note");
                if ui.button("Open Keyboard / Copilot Key Settings").clicked() {
                    let _ = win_bridge::shell_open("ms-settings:keyboard");
                    self.status_toast = Some(
                        "Hint: bind Copilot key or Win+C to trigger parget flyout power."
                            .to_string(),
                    );
                }
            });

            card_frame(ui, |ui| {
                ui.set_min_width(320.0);
                ui.heading("Actions Order, Visibility & Confirmations");
                let pf = &mut self.config.power_flyout;
                let mut move_req: Option<(PowerAction, bool)> = None;
                let mut toggle_vis: Option<PowerAction> = None;
                let order_len = pf.action_order.len();
                for (idx, act) in pf.action_order.iter().copied().enumerate() {
                    let mut shown = !pf.hidden_actions.contains(&act);
                    ui.horizontal(|ui| {
                        if ui
                            .checkbox(&mut shown, format!("{} {}", act.glyph(), act.label()))
                            .changed()
                        {
                            toggle_vis = Some(act);
                        }
                        if idx > 0 && ui.small_button("↑").clicked() {
                            move_req = Some((act, false));
                        }
                        if idx + 1 < order_len && ui.small_button("↓").clicked() {
                            move_req = Some((act, true));
                        }
                    });
                }
                if let Some((act, forward)) = move_req {
                    reorder_action(pf, act, forward);
                }
                if let Some(act) = toggle_vis {
                    toggle_action_hidden(pf, act);
                }
                ui.separator();
                ui.label(RichText::new("Confirmation Prompts").strong());
                ui.checkbox(&mut pf.confirm_shutdown, "Confirm Shut down");
                ui.checkbox(&mut pf.confirm_restart, "Confirm Restart / UEFI");
                ui.checkbox(&mut pf.confirm_sign_out, "Confirm Sign out");
                ui.checkbox(&mut pf.confirm_hibernate, "Confirm Hibernate");
                ui.separator();
                ui.label(RichText::new("Add Hidden Action Back:").size(11.0).strong());
                ui.horizontal_wrapped(|ui| {
                    for act in PowerAction::ALL {
                        if !pf.action_order.contains(&act)
                            && ui.small_button(format!("+ {}", act.label())).clicked()
                        {
                            pf.action_order.push(act);
                            pf.hidden_actions.retain(|a| *a != act);
                        }
                    }
                });
                ui.label(
                    RichText::new(
                        "Separate blur vs transparency sliders fall back cleanly to 1.0 opaque surface under High Contrast.",
                    )
                    .size(11.0)
                    .color(Color32::from_rgb(148, 163, 184)),
                );
            });
        });

        ui.add_space(10.0);

        card_frame(ui, |ui| {
            ui.heading("Live Power Flyout Preview");
            self.render_power_flyout_surface(ui, false);
        });

        ui.add_space(10.0);

        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.set_min_width(340.0);
                ui.heading("System Indicator Flyouts");
                let ind = &mut self.config.indicator_flyouts;
                egui::ComboBox::from_label("Anchor Position")
                    .selected_text(format!("{:?}", ind.position))
                    .show_ui(ui, |ui| {
                        for pos in [
                            IndicatorPosition::TopLeft,
                            IndicatorPosition::TopCenter,
                            IndicatorPosition::TopRight,
                            IndicatorPosition::BottomLeft,
                            IndicatorPosition::BottomCenter,
                            IndicatorPosition::BottomRight,
                        ] {
                            ui.selectable_value(&mut ind.position, pos, format!("{pos:?}"));
                        }
                    });
                ui.add(
                    egui::Slider::new(&mut ind.auto_dismiss_secs, 0.5..=10.0)
                        .text("Auto-dismiss (s)"),
                );
                ui.add(egui::Slider::new(&mut ind.scale, 0.75..=1.5).text("Scale"));
                ui.add(egui::Slider::new(&mut ind.opacity, 0.3..=1.0).text("Opacity"));
                ui.add(egui::Slider::new(&mut ind.corner_radius, 0.0..=28.0).text("Corner Radius"));
                ui.checkbox(&mut ind.hide_in_fullscreen, "Hide in Fullscreen apps");
                ui.checkbox(&mut ind.show_percentage, "Show Numeric Percentage");
                ui.checkbox(&mut ind.show_device_name, "Show Device Name");
                ui.checkbox(&mut ind.enable_volume, "Volume HUD");
                ui.checkbox(&mut ind.enable_brightness, "Brightness HUD");
                ui.checkbox(&mut ind.enable_lock_keys, "Caps / Num / Scroll Lock HUD");
                ui.checkbox(&mut ind.enable_mic, "Microphone Mute HUD");
                ui.checkbox(
                    &mut ind.enable_network,
                    "Network / Wi-Fi / BT / Battery HUD",
                );
                ui.checkbox(&mut ind.enable_media, "Media Mini-Card HUD");
                ui.checkbox(&mut ind.show_up_next, "Show 'Up Next' banner on media");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Repeat:");
                    for mode in [RepeatMode::Off, RepeatMode::All, RepeatMode::One] {
                        ui.selectable_value(&mut self.indicators.repeat, mode, mode.label());
                    }
                    ui.checkbox(&mut self.indicators.shuffle, "Shuffle");
                });
                ui.horizontal(|ui| {
                    ui.label("Up Next:");
                    ui.text_edit_singleline(&mut self.indicators.up_next_title);
                });
            });

            card_frame(ui, |ui| {
                ui.set_min_width(320.0);
                ui.heading("App Filter & Live HUD Tester");
                let ind = &mut self.config.indicator_flyouts;
                ui.horizontal(|ui| {
                    for mode in [
                        AppFilterMode::All,
                        AppFilterMode::Allowlist,
                        AppFilterMode::Blocklist,
                    ] {
                        ui.selectable_value(
                            &mut ind.media_app_filter_mode,
                            mode,
                            format!("{mode:?}"),
                        );
                    }
                });
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.new_filter_app);
                    if ui.button("Add App").clicked() && !self.new_filter_app.trim().is_empty() {
                        ind.media_app_list
                            .push(self.new_filter_app.trim().to_string());
                        self.new_filter_app.clear();
                    }
                });
                let mut rem = None;
                for (i, app) in ind.media_app_list.iter().enumerate() {
                    ui.horizontal(|ui| {
                        badge_pill(ui, app, accent2);
                        if ui.small_button("✕").clicked() {
                            rem = Some(i);
                        }
                    });
                }
                if let Some(i) = rem {
                    ind.media_app_list.remove(i);
                }
                ui.separator();
                ui.label(RichText::new("Trigger Test Flyouts:").strong());
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Volume 72%").clicked() {
                        self.indicators
                            .trigger_volume(ind, 0.72, false, "Speakers", false);
                    }
                    if ui.button("Muted").clicked() {
                        self.indicators
                            .trigger_volume(ind, 0.0, true, "Speakers", false);
                    }
                    if ui.button("Brightness 85%").clicked() {
                        self.indicators
                            .trigger_brightness(ind, 0.85, "Primary Display", false);
                    }
                    if ui.button("Mic Toggle").clicked() {
                        self.indicators.show(
                            ind,
                            IndicatorBanner {
                                kind: IndicatorKind::Microphone,
                                title: "Microphone".to_string(),
                                subtitle: "Muted".to_string(),
                                value: Some(0.0),
                                toggled: true,
                                ttl_secs: ind.auto_dismiss_secs,
                            },
                            false,
                        );
                    }
                    if ui.button("Caps Lock").clicked() {
                        self.indicators.show(
                            ind,
                            IndicatorBanner {
                                kind: IndicatorKind::LockKey,
                                title: "Caps Lock".to_string(),
                                subtitle: "ON".to_string(),
                                value: None,
                                toggled: true,
                                ttl_secs: ind.auto_dismiss_secs,
                            },
                            false,
                        );
                    }
                    if ui.button("Network").clicked() {
                        self.indicators.show(
                            ind,
                            IndicatorBanner {
                                kind: IndicatorKind::Network,
                                title: "Wi-Fi Connected".to_string(),
                                subtitle: "Bluetooth Ready · Battery OK".to_string(),
                                value: None,
                                toggled: true,
                                ttl_secs: ind.auto_dismiss_secs,
                            },
                            false,
                        );
                    }
                    if ui.button("Media Card").clicked() {
                        if self.indicators.up_next_title.is_empty() {
                            self.indicators.up_next_title = "Aurora Drift".to_string();
                        }
                        self.indicators.trigger_media(
                            ind,
                            &self.measures.media.source_app,
                            &self.measures.media.title,
                            &self.measures.media.artist,
                            false,
                        );
                    }
                });
                if let Some(ref active) = self.indicators.active {
                    ui.add_space(6.0);
                    Frame::new()
                        .fill(Color32::from_rgb(16, 22, 36))
                        .stroke(Stroke::new(1.0, accent))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new(&active.title).strong().color(accent));
                            if !active.subtitle.is_empty() {
                                ui.label(&active.subtitle);
                            }
                            if let Some(p) = active.value {
                                ui.add(egui::ProgressBar::new(p).show_percentage());
                            }
                        });
                }
            });
        });
    }

    /// Renders the interactive Power Menu Flyout surface (inline preview or floating overlay).
    pub(crate) fn render_power_flyout_surface(&mut self, ui: &mut egui::Ui, is_overlay: bool) {
        let pf = self.config.power_flyout.clone();
        let accent = self.accent();
        let alpha = compute_surface_alpha(
            pf.transparency,
            pf.blur_enabled,
            self.config.accessibility.high_contrast,
        );
        let alpha_u8 = (alpha * 255.0).round() as u8;
        let is_light =
            pf.theme_mode == FlyoutThemeMode::Light && !self.config.accessibility.high_contrast;
        let bg = if is_light {
            Color32::from_rgba_unmultiplied(244, 247, 252, alpha_u8)
        } else {
            Color32::from_rgba_unmultiplied(16, 21, 34, alpha_u8)
        };
        let fg = if is_light {
            Color32::from_rgb(20, 26, 40)
        } else {
            Color32::from_rgb(236, 242, 252)
        };

        let visible = visible_actions(&pf);
        Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0, accent.gamma_multiply(0.55)))
            .corner_radius(CornerRadius::same(
                pf.corner_radius.round().clamp(0.0, 28.0) as u8,
            ))
            .inner_margin(14.0)
            .show(ui, |ui| {
                let mut activated: Option<PowerAction> = None;
                let vertical = pf.layout == FlyoutLayout::VerticalRail || pf.position.is_vertical();

                if vertical {
                    for (idx, act) in visible.iter().enumerate() {
                        let selected = idx == self.power_flyout.selected_index;
                        let text = if pf.show_labels {
                            format!("{} {}", act.glyph(), act.label())
                        } else {
                            act.glyph().to_string()
                        };
                        let btn = egui::Button::new(RichText::new(text).color(if selected {
                            Color32::WHITE
                        } else {
                            fg
                        }))
                        .fill(if selected {
                            accent
                        } else {
                            Color32::TRANSPARENT
                        });
                        if ui
                            .add_sized([165.0 * pf.size_scale, 34.0 * pf.size_scale], btn)
                            .clicked()
                        {
                            self.power_flyout.selected_index = idx;
                            activated = Some(*act);
                        }
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (idx, act) in visible.iter().enumerate() {
                            let selected = idx == self.power_flyout.selected_index;
                            let text = if pf.show_labels {
                                format!("{} {}", act.glyph(), act.label())
                            } else {
                                act.glyph().to_string()
                            };
                            let base = match pf.layout {
                                FlyoutLayout::Cards => [102.0, 62.0],
                                FlyoutLayout::Grid => [112.0, 44.0],
                                _ => [94.0, 36.0],
                            };
                            let size = [base[0] * pf.size_scale, base[1] * pf.size_scale];
                            let btn = egui::Button::new(
                                RichText::new(text)
                                    .color(if selected { Color32::WHITE } else { fg })
                                    .strong(),
                            )
                            .fill(if selected {
                                accent
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(
                                if selected && pf.show_accent_indicator {
                                    Stroke::new(1.5, accent)
                                } else {
                                    Stroke::NONE
                                },
                            );
                            if ui.add_sized(size, btn).clicked() {
                                self.power_flyout.selected_index = idx;
                                activated = Some(*act);
                            }
                        }
                    });
                }

                if let Some(act) = activated {
                    let outcome = self.power_flyout.request_action(act, &pf);
                    if let PowerActivateOutcome::NeedsConfirmation(a) = outcome {
                        self.status_toast = Some(format!("Confirm '{}' to proceed.", a.label()));
                    } else if let Some(ref msg) = self.power_flyout.last_status {
                        self.status_toast = Some(msg.clone());
                    }
                }

                if let Some(pending) = self.power_flyout.pending_confirmation {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            Color32::from_rgb(251, 191, 36),
                            format!("Confirm '{}'?", pending.label()),
                        );
                        if ui.button("Confirm").clicked() {
                            let _ = self.power_flyout.confirm_pending(&pf);
                            if let Some(ref msg) = self.power_flyout.last_status {
                                self.status_toast = Some(msg.clone());
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.power_flyout.cancel_pending();
                        }
                    });
                }

                if pf.show_shortcuts_hint {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(if is_overlay {
                            "←/→/↑/↓ Navigate  ·  Enter Activate  ·  Esc Dismiss"
                        } else {
                            "Alt+Q Open Overlay  ·  Arrows Navigate  ·  Enter Confirm  ·  Esc Close"
                        })
                        .size(10.5)
                        .color(Color32::from_rgb(148, 163, 184)),
                    );
                }
            });
    }
}
