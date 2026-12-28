//! Native System Fonts manager view for Parget Control Hub.
//!
//! Provides preflight diagnostics, primary & folder font loading, live specimen preview,
//! per-weight slot overrides, vertical metric normalization, safe backup/apply/restore,
//! and a curated open-source font family browser.

use crate::app::PargetHubApp;
use crate::components::*;
use egui::{Color32, RichText};
use module_fonts::{
    FontInstallState, FontMetadata, FontSelection, FontWorkflow, OperationResult, PreflightReport,
    SlotLabel, builtin_curated_families, inspect_font, targets::all_weight_slots,
};
use std::collections::BTreeMap;
use std::path::Path;

/// UI state backing the System Fonts tab in Parget Control Hub.
pub(crate) struct FontManagerState {
    pub(crate) workflow: FontWorkflow,
    pub(crate) selection: FontSelection,
    pub(crate) preflight: PreflightReport,
    pub(crate) primary_input: String,
    pub(crate) folder_input: String,
    pub(crate) mono_input: String,
    pub(crate) variable_input: String,
    pub(crate) slot_drafts: BTreeMap<String, String>,
    pub(crate) primary_meta: Option<FontMetadata>,
    pub(crate) specimen_text: String,
    pub(crate) specimen_size: f32,
    pub(crate) catalog_filter: String,
    pub(crate) catalog_repo_draft: String,
    pub(crate) last_result: Option<OperationResult>,
}

impl FontManagerState {
    pub(crate) fn new(include_regional: bool, catalog_repo: Option<&str>) -> Self {
        let workflow = FontWorkflow::discover();
        let preflight = workflow.collect_preflight(include_regional);
        Self {
            workflow,
            selection: FontSelection::default(),
            preflight,
            primary_input: String::new(),
            folder_input: String::new(),
            mono_input: String::new(),
            variable_input: String::new(),
            slot_drafts: BTreeMap::new(),
            primary_meta: None,
            specimen_text: "The quick brown fox jumps over the lazy dog — 0123456789\nSystem Settings · Display · Wi-Fi · Volume 84%\nfn main() { println!(\"Parget\"); }".to_string(),
            specimen_size: 16.0,
            catalog_filter: "All".to_string(),
            catalog_repo_draft: catalog_repo.unwrap_or_default().to_string(),
            last_result: None,
        }
    }

    pub(crate) fn refresh_preflight(&mut self, include_regional: bool) {
        self.preflight = self.workflow.collect_preflight(include_regional);
    }
}

impl PargetHubApp {
    pub(crate) fn view_fonts(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let accent2 = self.accent2();
        let include_regional = self.config.system_fonts.include_regional;
        let normalize_metrics = self.config.system_fonts.normalize_line_metrics;
        let update_substitutes = self.config.system_fonts.update_substitutes;

        ui.label(
            RichText::new(
                "Replace default Windows 10/11 UI and monospace fonts via verified backups and identity-cloned TrueType (.ttf) tables — zero background injection.",
            )
            .size(13.0)
            .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(10.0);

        // 1. Preflight status strip
        card_frame(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Preflight Status");
                let state_color = match self.fonts.preflight.install_state {
                    FontInstallState::Clean => Color32::from_rgb(52, 211, 153),
                    FontInstallState::Managed => accent,
                    FontInstallState::Partial => Color32::from_rgb(251, 191, 36),
                    FontInstallState::PendingRebootApply
                    | FontInstallState::PendingRebootRestore => Color32::from_rgb(244, 114, 182),
                };
                badge_pill(ui, self.fonts.preflight.install_state.label(), state_color);
                badge_pill(ui, &self.fonts.preflight.os_label, accent2);
                badge_pill(
                    ui,
                    if self.fonts.preflight.is_admin {
                        "Admin: Elevated"
                    } else {
                        "Admin: Standard"
                    },
                    if self.fonts.preflight.is_admin {
                        Color32::from_rgb(52, 211, 153)
                    } else {
                        Color32::from_rgb(251, 191, 36)
                    },
                );
                if ui.button("Refresh").clicked() {
                    self.fonts.refresh_preflight(include_regional);
                    self.status_toast = Some("Refreshed system font preflight status.".to_string());
                }
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                metric_card(
                    ui,
                    "Backups",
                    &self.fonts.preflight.backup_count.to_string(),
                    "verified originals",
                    Color32::from_rgb(52, 211, 153),
                );
                metric_card(
                    ui,
                    "Active Slots",
                    &self.fonts.preflight.active_slot_count.to_string(),
                    "UI + Variable + Mono",
                    accent,
                );
                metric_card(
                    ui,
                    "Regional CJK",
                    &self.fonts.preflight.regional_target_count.to_string(),
                    "detected stacks",
                    accent2,
                );
                metric_card(
                    ui,
                    "Disk Budget",
                    &format!("{} MB", self.fonts.preflight.required_disk_mb),
                    "recommended free",
                    Color32::from_rgb(244, 114, 182),
                );
            });
            for warn in &self.fonts.preflight.warnings {
                ui.colored_label(Color32::from_rgb(251, 191, 36), format!("• {warn}"));
            }
            ui.label(
                RichText::new(format!(
                    "Fonts dir: {}   |   Backup dir: {}",
                    self.fonts.workflow.paths.fonts_dir.display(),
                    self.fonts.workflow.paths.backup_dir.display()
                ))
                .size(11.0)
                .color(Color32::from_rgb(148, 163, 184)),
            );
        });

        ui.add_space(10.0);

        // 2. Primary font & folder selection
        card_frame(ui, |ui| {
            ui.heading("Select Font Family (.ttf)");
            let weights = self.fonts.workflow.system_weights();

            ui.horizontal(|ui| {
                ui.label("Primary Regular:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fonts.primary_input)
                        .desired_width(420.0)
                        .hint_text("/path/to/Inter-Regular.ttf or C:\\Fonts\\Inter-Regular.ttf"),
                );
                if ui.button("Load & Auto-Detect").clicked() {
                    let path = self.fonts.primary_input.trim().to_string();
                    match self
                        .fonts
                        .selection
                        .set_primary_font(Path::new(&path), &weights)
                    {
                        Ok(meta) => {
                            self.config.system_fonts.last_primary_path = Some(path);
                            self.fonts.primary_meta = Some(meta.clone());
                            self.status_toast = Some(format!(
                                "Loaded '{}' and auto-detected matching sibling weights.",
                                meta.full_name
                            ));
                        }
                        Err(err) => {
                            self.status_toast = Some(format!("Font error: {err}"));
                        }
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Batch Folder:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fonts.folder_input)
                        .desired_width(420.0)
                        .hint_text("Folder containing UI + Mono .ttf files"),
                );
                if ui.button("Load Folder").clicked() {
                    let folder = self.fonts.folder_input.trim().to_string();
                    match self
                        .fonts
                        .selection
                        .load_folder(Path::new(&folder), &weights)
                    {
                        Ok(meta) => {
                            self.fonts.primary_input = self
                                .fonts
                                .selection
                                .paths
                                .get("regular")
                                .map(|p| p.display().to_string())
                                .unwrap_or_default();
                            self.config.system_fonts.last_primary_path =
                                Some(self.fonts.primary_input.clone());
                            self.fonts.primary_meta = Some(meta.clone());
                            self.status_toast = Some(format!(
                                "Loaded folder with primary '{}' across {} slot(s).",
                                meta.full_name,
                                self.fonts.selection.paths.len()
                            ));
                        }
                        Err(err) => {
                            self.status_toast = Some(format!("Folder error: {err}"));
                        }
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Monospace Override:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fonts.mono_input)
                        .desired_width(260.0)
                        .hint_text("JetBrainsMono-Regular.ttf"),
                );
                if ui.button("Set Consolas").clicked() {
                    let p = self.fonts.mono_input.trim().to_string();
                    match self
                        .fonts
                        .selection
                        .set_slot_override("consolas_regular", Path::new(&p))
                    {
                        Ok(m) => {
                            self.config.system_fonts.last_mono_path = Some(p);
                            self.status_toast =
                                Some(format!("Assigned monospace '{}'.", m.full_name));
                        }
                        Err(err) => self.status_toast = Some(format!("Mono error: {err}")),
                    }
                }
                ui.separator();
                ui.label("Variable UI:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fonts.variable_input)
                        .desired_width(220.0)
                        .hint_text("InterVariable.ttf"),
                );
                if ui.button("Set Variable").clicked() {
                    let p = self.fonts.variable_input.trim().to_string();
                    match self
                        .fonts
                        .selection
                        .set_slot_override("variable", Path::new(&p))
                    {
                        Ok(m) => {
                            self.config.system_fonts.last_variable_path = Some(p);
                            self.status_toast =
                                Some(format!("Assigned Variable UI '{}'.", m.full_name));
                        }
                        Err(err) => self.status_toast = Some(format!("Variable error: {err}")),
                    }
                }
            });
        });

        ui.add_space(10.0);

        // 3. Live specimen preview & parsed font metrics
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Specimen Preview & Metrics");
                ui.add_space(12.0);
                ui.add(
                    egui::Slider::new(&mut self.fonts.specimen_size, 11.0..=36.0)
                        .text("Preview pt"),
                );
            });
            ui.add(
                egui::TextEdit::multiline(&mut self.fonts.specimen_text)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::proportional(self.fonts.specimen_size)),
            );

            if let Some(ref meta) = self.fonts.primary_meta {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    badge_pill(ui, &meta.family_name, accent);
                    badge_pill(ui, &meta.subfamily_name, accent2);
                    badge_pill(
                        ui,
                        &format!("Weight {}", meta.weight_class),
                        Color32::from_rgb(52, 211, 153),
                    );
                    badge_pill(
                        ui,
                        &format!("{} UPM", meta.units_per_em),
                        Color32::from_rgb(148, 163, 184),
                    );
                    badge_pill(
                        ui,
                        &format!("{} glyphs", meta.num_glyphs),
                        Color32::from_rgb(148, 163, 184),
                    );
                    if meta.is_variable {
                        badge_pill(ui, "Variable (fvar)", Color32::from_rgb(244, 114, 182));
                    } else {
                        badge_pill(ui, "Static TTF", Color32::from_rgb(52, 211, 153));
                    }
                    if meta.has_dsig {
                        badge_pill(
                            ui,
                            "DSIG stripped on compile",
                            Color32::from_rgb(251, 191, 36),
                        );
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "Foundry: {}  |  hhea: {:?}/{:?}/{:?}  |  OS/2 Typo: {:?}/{:?}/{:?}  |  Win: {:?}/{:?}",
                        if meta.manufacturer.is_empty() {
                            "Unknown"
                        } else {
                            &meta.manufacturer
                        },
                        meta.hhea_ascent,
                        meta.hhea_descent,
                        meta.hhea_line_gap,
                        meta.s_typo_ascender,
                        meta.s_typo_descender,
                        meta.s_typo_line_gap,
                        meta.us_win_ascent,
                        meta.us_win_descent,
                    ))
                    .size(11.5)
                    .color(Color32::from_rgb(148, 163, 184)),
                );
            }
        });

        ui.add_space(10.0);

        // 4. Compatibility options & primary action bar
        card_frame(ui, |ui| {
            ui.heading("Compatibility & Safety");
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut self.config.system_fonts.normalize_line_metrics,
                    "Normalize vertical line metrics (match stock baseline)",
                );
                ui.checkbox(
                    &mut self.config.system_fonts.update_substitutes,
                    "Update FontSubstitutes (MS Shell Dlg / Tahoma / Cascadia)",
                );
                ui.checkbox(
                    &mut self.config.system_fonts.include_regional,
                    "Track regional CJK stacks in preflight",
                );
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Dry-Run Plan Check").clicked() {
                    let res = self.fonts.workflow.apply(
                        &self.fonts.selection,
                        normalize_metrics,
                        update_substitutes,
                        include_regional,
                        true,
                    );
                    self.status_toast = Some(res.message.clone());
                    self.fonts.last_result = Some(res);
                }
                if ui
                    .button(RichText::new("Apply Custom Fonts").strong().color(accent))
                    .clicked()
                {
                    let res = self.fonts.workflow.apply(
                        &self.fonts.selection,
                        normalize_metrics,
                        update_substitutes,
                        include_regional,
                        false,
                    );
                    self.status_toast = Some(res.message.clone());
                    self.fonts.last_result = Some(res);
                    self.fonts.refresh_preflight(include_regional);
                }
                if ui.button("Restore Original Fonts").clicked() {
                    let res = self.fonts.workflow.restore(false);
                    self.status_toast = Some(res.message.clone());
                    self.fonts.last_result = Some(res);
                    self.fonts.refresh_preflight(include_regional);
                }
                if ui.button("Broadcast WM_FONTCHANGE").clicked() {
                    let warns = module_fonts::refresh_font_cache_best_effort();
                    self.status_toast = Some(if warns.is_empty() {
                        "Broadcasted WM_FONTCHANGE to open applications.".to_string()
                    } else {
                        warns.join(" ")
                    });
                }
            });

            if let Some(ref res) = self.fonts.last_result {
                ui.add_space(6.0);
                let col = if res.ok {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_rgb(248, 113, 113)
                };
                ui.colored_label(col, &res.message);
                if !res.warnings.is_empty() {
                    ui.collapsing(format!("Warnings ({})", res.warnings.len()), |ui| {
                        for w in &res.warnings {
                            ui.label(RichText::new(format!("• {w}")).size(11.5));
                        }
                    });
                }
                if !res.staged_files.is_empty() {
                    ui.collapsing(
                        format!("Staged Artifacts ({})", res.staged_files.len()),
                        |ui| {
                            for s in &res.staged_files {
                                ui.label(RichText::new(s).size(11.0).monospace());
                            }
                        },
                    );
                }
            }
        });

        ui.add_space(10.0);

        // 5. Individual weight slot cards
        card_frame(ui, |ui| {
            ui.heading("Per-Weight Slot Overrides (17 System Slots)");
            let weights = self.fonts.workflow.system_weights();
            let slots = all_weight_slots();
            let mut action_set: Option<(String, String)> = None;
            let mut action_reset: Option<String> = None;

            for slot in &slots {
                let label_kind = self
                    .fonts
                    .selection
                    .labels
                    .get(&slot.key)
                    .copied()
                    .unwrap_or(SlotLabel::Unset);
                let assigned = self.fonts.selection.paths.get(&slot.key);
                let badge_col = match label_kind {
                    SlotLabel::Primary => accent,
                    SlotLabel::Manual => Color32::from_rgb(244, 114, 182),
                    SlotLabel::AutoDetected => Color32::from_rgb(52, 211, 153),
                    SlotLabel::Unset => Color32::from_rgb(100, 116, 139),
                };

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&slot.label).strong());
                    ui.label(
                        RichText::new(format!("({})", slot.system_filename))
                            .size(11.0)
                            .monospace()
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                    badge_pill(ui, label_kind.as_str(), badge_col);
                    if let Some(p) = assigned {
                        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("file.ttf");
                        ui.label(RichText::new(fname).size(12.0));
                        if let Ok(meta) = inspect_font(p) {
                            ui.label(
                                RichText::new(format!(
                                    "[w{}{}]",
                                    meta.weight_class,
                                    if meta.is_italic { " italic" } else { "" }
                                ))
                                .size(11.0)
                                .color(Color32::from_rgb(148, 163, 184)),
                            );
                        }
                    }
                    let draft = self.fonts.slot_drafts.entry(slot.key.clone()).or_default();
                    ui.add(
                        egui::TextEdit::singleline(draft)
                            .desired_width(180.0)
                            .hint_text("override .ttf path"),
                    );
                    if ui.small_button("Set").clicked() && !draft.trim().is_empty() {
                        action_set = Some((slot.key.clone(), draft.trim().to_string()));
                    }
                    if ui.small_button("Reset").clicked() {
                        action_reset = Some(slot.key.clone());
                    }
                });
            }

            if let Some((slot_key, path)) = action_set {
                match self
                    .fonts
                    .selection
                    .set_slot_override(&slot_key, Path::new(&path))
                {
                    Ok(meta) => {
                        self.status_toast = Some(format!(
                            "Overrode slot '{slot_key}' with '{}'.",
                            meta.full_name
                        ));
                    }
                    Err(err) => {
                        self.status_toast = Some(format!("Override error: {err}"));
                    }
                }
            }
            if let Some(slot_key) = action_reset {
                self.fonts
                    .selection
                    .reset_slot_override(&slot_key, &weights);
                self.status_toast = Some(format!("Reset slot '{slot_key}' to auto-detection."));
            }
        });

        ui.add_space(10.0);

        // 6. Curated open-source font families catalog
        card_frame(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Curated Open-Source Font Families");
                ui.add_space(12.0);
                for cat in ["All", "UI Sans", "Monospace", "Accessibility"] {
                    if ui
                        .selectable_label(self.fonts.catalog_filter == cat, cat)
                        .clicked()
                    {
                        self.fonts.catalog_filter = cat.to_string();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("Optional custom remote repo (owner/repo):");
                ui.add(
                    egui::TextEdit::singleline(&mut self.fonts.catalog_repo_draft)
                        .desired_width(240.0)
                        .hint_text("leave empty or set owner/repo"),
                );
                if ui.button("Save Repo").clicked() {
                    let trimmed = self.fonts.catalog_repo_draft.trim();
                    self.config.system_fonts.catalog_repo =
                        (!trimmed.is_empty()).then(|| trimmed.to_string());
                    self.status_toast = Some("Updated optional font catalog repo.".to_string());
                }
            });
            ui.add_space(6.0);
            for family in builtin_curated_families() {
                if self.fonts.catalog_filter != "All"
                    && family.category != self.fonts.catalog_filter
                {
                    continue;
                }
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&family.name).size(14.5).strong());
                        badge_pill(ui, &family.category, accent);
                        badge_pill(ui, &family.license, Color32::from_rgb(52, 211, 153));
                        if let Some(ref mono) = family.paired_mono {
                            badge_pill(ui, &format!("Pairs: {mono}"), accent2);
                        }
                    });
                    ui.label(
                        RichText::new(&family.weights_summary)
                            .size(11.5)
                            .color(accent),
                    );
                    ui.label(
                        RichText::new(&family.notes)
                            .size(12.0)
                            .color(Color32::from_rgb(186, 198, 214)),
                    );
                    if ui.small_button("Open Project Page").clicked() {
                        let _ = win_bridge::shell_open(&family.homepage_url);
                    }
                });
            }
        });
    }
}
