//! Smart sibling weight detection, batch folder loading, and pre-compile selection validation.

use crate::sfnt::{FontMetadata, inspect_font};
use crate::targets::{CONSOLAS_WEIGHTS, managed_filename, registry_name_for_slot, weight_target};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// How a font weight slot received its currently assigned file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SlotLabel {
    /// No font file assigned yet.
    #[default]
    Unset,
    /// User-selected primary regular font.
    Primary,
    /// Matched automatically from sibling files in the same folder.
    AutoDetected,
    /// Explicitly overridden by the user for this individual slot.
    Manual,
}

impl SlotLabel {
    /// Short display badge text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unset => "unset",
            Self::Primary => "primary",
            Self::AutoDetected => "auto-detected",
            Self::Manual => "manual",
        }
    }
}

/// Active per-slot font file selections and provenance labels.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FontSelection {
    /// Slot key → selected `.ttf` path.
    pub paths: BTreeMap<String, PathBuf>,
    /// Slot key → provenance label.
    pub labels: BTreeMap<String, SlotLabel>,
}

impl FontSelection {
    /// Sets the primary regular font and auto-detects matching sibling weights (UI + variable + mono).
    pub fn set_primary_font(
        &mut self,
        path: &Path,
        system_weights: &BTreeMap<String, String>,
    ) -> Result<FontMetadata, String> {
        let meta = inspect_font(path).map_err(|e| e.to_string())?;
        if meta.is_variable {
            return Err(
                "Variable fonts cannot be assigned to the primary static Regular slot. Choose a static .ttf here and assign variable fonts to the Variable UI slot."
                    .to_string(),
            );
        }
        let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let detected = detect_weight_overrides(&resolved, system_weights, &BTreeMap::new());

        self.paths.insert("regular".to_string(), resolved.clone());
        self.labels
            .insert("regular".to_string(), SlotLabel::Primary);

        for slot in system_weights.keys() {
            if slot == "regular" {
                continue;
            }
            let picked = detected
                .get(slot)
                .cloned()
                .unwrap_or_else(|| resolved.clone());
            self.paths.insert(slot.clone(), picked);
            self.labels.insert(slot.clone(), SlotLabel::AutoDetected);
        }
        Ok(meta)
    }

    /// Sets a manual override for one individual weight slot (and auto-fills companion mono slots).
    pub fn set_slot_override(&mut self, slot: &str, path: &Path) -> Result<FontMetadata, String> {
        let meta = inspect_font(path).map_err(|e| e.to_string())?;
        if meta.is_variable && slot != "variable" {
            return Err(
                "Variable fonts can only be assigned to the Variable UI slot. Choose a static .ttf file for static weights."
                    .to_string(),
            );
        }
        if slot == "variable" && !meta.is_variable {
            return Err(
                "The Variable UI slot requires a variable TrueType (.ttf) font containing an 'fvar' table."
                    .to_string(),
            );
        }
        let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.paths.insert(slot.to_string(), resolved.clone());
        self.labels.insert(slot.to_string(), SlotLabel::Manual);

        if slot.starts_with("consolas_") {
            let mono_weights: BTreeMap<String, String> = CONSOLAS_WEIGHTS
                .iter()
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect();
            let detected = detect_weight_overrides(&resolved, &mono_weights, &BTreeMap::new());
            for (mono_slot, mono_path) in detected {
                if mono_slot != slot
                    && self.labels.get(&mono_slot).copied() != Some(SlotLabel::Manual)
                {
                    self.paths.insert(mono_slot.clone(), mono_path);
                    self.labels.insert(mono_slot, SlotLabel::AutoDetected);
                }
            }
        }
        Ok(meta)
    }

    /// Resets a slot override back to auto-detection from the primary or mono root font.
    pub fn reset_slot_override(&mut self, slot: &str, system_weights: &BTreeMap<String, String>) {
        let Some(primary) = self.paths.get("regular").cloned() else {
            return;
        };
        if slot == "regular" {
            self.labels
                .insert("regular".to_string(), SlotLabel::Primary);
            return;
        }
        if slot == "consolas_regular" {
            let mono_weights: BTreeMap<String, String> = CONSOLAS_WEIGHTS
                .iter()
                .map(|&(k, v)| (k.to_string(), v.to_string()))
                .collect();
            let detected = detect_weight_overrides(&primary, &mono_weights, &BTreeMap::new());
            self.labels
                .insert("consolas_regular".to_string(), SlotLabel::AutoDetected);
            for mono_slot in mono_weights.keys() {
                if mono_slot == "consolas_regular"
                    || self.labels.get(mono_slot).copied() != Some(SlotLabel::Manual)
                {
                    let chosen = detected
                        .get(mono_slot)
                        .cloned()
                        .unwrap_or_else(|| primary.clone());
                    self.paths.insert(mono_slot.clone(), chosen);
                    self.labels
                        .insert(mono_slot.clone(), SlotLabel::AutoDetected);
                }
            }
            return;
        }
        if slot.starts_with("consolas_") {
            let mono_root =
                if self.labels.get("consolas_regular").copied() == Some(SlotLabel::Manual) {
                    self.paths
                        .get("consolas_regular")
                        .cloned()
                        .unwrap_or_else(|| primary.clone())
                } else {
                    primary.clone()
                };
            let mut single = BTreeMap::new();
            if let Some(sys) = system_weights.get(slot) {
                single.insert(slot.to_string(), sys.clone());
            }
            let detected = detect_weight_overrides(&mono_root, &single, &BTreeMap::new());
            let chosen = detected.get(slot).cloned().unwrap_or(mono_root);
            self.paths.insert(slot.to_string(), chosen);
            self.labels
                .insert(slot.to_string(), SlotLabel::AutoDetected);
            return;
        }

        let mut single = BTreeMap::new();
        if let Some(sys) = system_weights.get(slot) {
            single.insert(slot.to_string(), sys.clone());
        }
        let detected = detect_weight_overrides(&primary, &single, &BTreeMap::new());
        let chosen = detected.get(slot).cloned().unwrap_or(primary);
        self.paths.insert(slot.to_string(), chosen);
        self.labels
            .insert(slot.to_string(), SlotLabel::AutoDetected);
    }

    /// Loads a folder of `.ttf` files by choosing the best Regular static font as primary
    /// and automatically pairing all UI, Variable, and monospace siblings.
    pub fn load_folder(
        &mut self,
        folder: &Path,
        system_weights: &BTreeMap<String, String>,
    ) -> Result<FontMetadata, String> {
        let entries = fs::read_dir(folder)
            .map_err(|e| format!("Failed to read font folder '{}': {e}", folder.display()))?;
        let mut static_candidates: Vec<(PathBuf, FontMetadata)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let is_ttf = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ttf"));
            if !is_ttf {
                continue;
            }
            if let Ok(meta) = inspect_font(&path)
                && !meta.is_variable
            {
                static_candidates.push((path, meta));
            }
        }
        if static_candidates.is_empty() {
            return Err(format!(
                "No valid static TrueType (.ttf) fonts found in '{}'.",
                folder.display()
            ));
        }

        // Pick the best upright Regular UI font (avoiding mono fonts as primary when UI fonts exist).
        static_candidates.sort_by_key(|(path, meta)| {
            let lower = format!(
                "{} {}",
                meta.family_name.to_lowercase(),
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_lowercase()
            );
            let is_mono_penalty = i32::from(is_mono_name(&lower)) * 500;
            let italic_penalty = i32::from(meta.is_italic) * 300;
            let weight_dist = (i32::from(meta.weight_class) - 400).abs();
            let reg_bonus = if lower.contains("regular") { -40 } else { 0 };
            is_mono_penalty + italic_penalty + weight_dist + reg_bonus
        });

        let best_primary = static_candidates[0].0.clone();
        self.set_primary_font(&best_primary, system_weights)
    }
}

/// One validated font replacement entry ready for identity cloning and staging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontPlanEntry {
    /// Weight slot key (e.g., `regular`, `semibold`, `consolas_regular`).
    pub weight: String,
    /// Validated source `.ttf` path.
    pub source_path: PathBuf,
    /// Provenance label (`primary`, `auto-detected`, `manual`).
    pub source_label: SlotLabel,
    /// Canonical Windows system filename being replaced.
    pub system_filename: String,
    /// Windows `Fonts` registry value name.
    pub registry_name: String,
    /// Compiled managed filename written into the staging/fonts directory.
    pub generated_filename: String,
    /// Source font family name.
    pub family_name: String,
    /// Source font full name.
    pub full_name: String,
    /// Source `OS/2.usWeightClass`.
    pub weight_class: u16,
    /// Source italic flag.
    pub is_italic: bool,
    /// True if source is a variable font (`fvar`).
    pub is_variable: bool,
}

/// Result of validating a complete [`FontSelection`] against active system slots.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValidationSummary {
    /// Compiled replacement entries.
    pub entries: Vec<FontPlanEntry>,
    /// Blocking validation errors.
    pub errors: Vec<String>,
    /// Non-blocking informational warnings.
    pub warnings: Vec<String>,
}

impl ValidationSummary {
    /// True when no errors occurred and at least one entry is scheduled.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.errors.is_empty() && !self.entries.is_empty()
    }
}

fn clean_family_root(text: &str) -> String {
    let mut cleaned = text.to_lowercase();
    for suffix in [
        "bold italic",
        "semibold italic",
        "semilight italic",
        "light italic",
        "black italic",
        "extrabold",
        "semibold",
        "semilight",
        "regular",
        "medium",
        "normal",
        "italic",
        "oblique",
        "black",
        "heavy",
        "bold",
        "light",
        "thin",
        "mono",
        "code",
    ] {
        cleaned = cleaned.replace(suffix, " ");
    }
    cleaned
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_mono_name(lower: &str) -> bool {
    lower.contains("mono")
        || lower.contains("code")
        || lower.contains("consola")
        || lower.contains("jetbrains")
        || lower.contains("hack")
        || lower.contains("courier")
        || lower.contains("meslo")
        || lower.contains("cascadia")
}

fn score_candidate(
    path: &Path,
    meta: &FontMetadata,
    target_weight: u16,
    target_italic: bool,
    is_mono_target: bool,
    primary_root: &str,
) -> i32 {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let full = format!(
        "{} {} {} {}",
        meta.family_name.to_lowercase(),
        meta.subfamily_name.to_lowercase(),
        meta.full_name.to_lowercase(),
        stem
    );
    let cand_is_mono = is_mono_name(&full);

    let mut score: i32 = 1000;

    // Weight distance (exact match heavily favored).
    let weight_diff = (i32::from(meta.weight_class) - i32::from(target_weight)).abs();
    score -= weight_diff * 2;

    // Italic / upright alignment is critical.
    if meta.is_italic == target_italic {
        score += 350;
    } else {
        score -= 600;
    }

    // Separate monospace and proportional UI families cleanly.
    if is_mono_target {
        if cand_is_mono {
            score += 450;
        } else {
            score -= 150;
        }
    } else if cand_is_mono {
        score -= 400;
    }

    // Reward same-family siblings when matching UI weights.
    let cand_root = clean_family_root(&format!("{} {}", meta.family_name, stem));
    if !primary_root.is_empty()
        && !cand_root.is_empty()
        && (cand_root.contains(primary_root) || primary_root.contains(&cand_root))
    {
        score += if is_mono_target { 80 } else { 220 };
    }

    // Filename / subfamily semantic hints.
    match target_weight {
        300 if full.contains("light") && !full.contains("semilight") => score += 90,
        350 if full.contains("semilight") => score += 110,
        400 if full.contains("regular") || full.contains("book") || full.contains("normal") => {
            score += 60
        }
        600 if full.contains("semibold") || full.contains("demibold") => score += 90,
        700 if full.contains("bold")
            && !full.contains("semibold")
            && !full.contains("extrabold") =>
        {
            score += 90
        }
        900 if full.contains("black") || full.contains("heavy") => score += 90,
        _ => {}
    }

    score
}

/// Scans the folder containing `primary_path` and auto-selects the best matching `.ttf`
/// file for every requested system font weight slot.
#[must_use]
pub fn detect_weight_overrides(
    primary_path: &Path,
    weights: &BTreeMap<String, String>,
    manual_overrides: &BTreeMap<String, PathBuf>,
) -> BTreeMap<String, PathBuf> {
    let mut detected = BTreeMap::new();
    let Ok(primary_meta) = inspect_font(primary_path) else {
        return detected;
    };
    let primary_canon = primary_path
        .canonicalize()
        .unwrap_or_else(|_| primary_path.to_path_buf());
    let primary_root = clean_family_root(&format!(
        "{} {}",
        primary_meta.family_name,
        primary_canon
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    ));

    let mut static_candidates: Vec<(PathBuf, FontMetadata)> = Vec::new();
    let mut variable_candidates: Vec<(PathBuf, FontMetadata)> = Vec::new();

    if let Some(folder) = primary_canon.parent()
        && let Ok(entries) = fs::read_dir(folder)
    {
        for entry in entries.flatten() {
            let cand = entry.path();
            if !cand.is_file() {
                continue;
            }
            let is_ttf = cand
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ttf"));
            if !is_ttf {
                continue;
            }
            let Ok(meta) = inspect_font(&cand) else {
                continue;
            };
            let canon = cand.canonicalize().unwrap_or(cand);
            if meta.is_variable {
                variable_candidates.push((canon, meta));
            } else {
                static_candidates.push((canon, meta));
            }
        }
    }

    if !static_candidates.iter().any(|(p, _)| p == &primary_canon) && !primary_meta.is_variable {
        static_candidates.push((primary_canon.clone(), primary_meta));
    }

    for slot in weights.keys() {
        if let Some(override_path) = manual_overrides.get(slot)
            && override_path.exists()
        {
            detected.insert(
                slot.clone(),
                override_path
                    .canonicalize()
                    .unwrap_or_else(|_| override_path.clone()),
            );
            continue;
        }

        if slot == "variable" {
            let best_var = variable_candidates
                .iter()
                .find(|(p, m)| {
                    let cand_root = clean_family_root(&format!(
                        "{} {}",
                        m.family_name,
                        p.file_stem().and_then(|s| s.to_str()).unwrap_or_default()
                    ));
                    !primary_root.is_empty() && cand_root.contains(&primary_root)
                })
                .or_else(|| variable_candidates.first())
                .map(|(p, _)| p.clone())
                .unwrap_or_else(|| primary_canon.clone());
            detected.insert(slot.clone(), best_var);
            continue;
        }

        let Some((target_weight, target_italic)) = weight_target(slot) else {
            continue;
        };
        let is_mono = slot.starts_with("consolas_");

        let best = static_candidates
            .iter()
            .max_by_key(|(p, m)| {
                score_candidate(p, m, target_weight, target_italic, is_mono, &primary_root)
            })
            .map(|(p, _)| p.clone())
            .unwrap_or_else(|| primary_canon.clone());
        detected.insert(slot.clone(), best);
    }

    detected
}

/// Fills missing slots using the primary regular font (and `consolas_regular` for mono slots).
#[must_use]
pub fn resolve_font_selection(
    selection: &BTreeMap<String, PathBuf>,
    weights: &BTreeMap<String, String>,
) -> BTreeMap<String, PathBuf> {
    let Some(regular) = selection.get("regular") else {
        return BTreeMap::new();
    };
    let mono_fallback = selection.get("consolas_regular").unwrap_or(regular);
    let mut resolved = BTreeMap::new();
    for slot in weights.keys() {
        let picked = if slot.starts_with("consolas_") {
            selection.get(slot).unwrap_or(mono_fallback)
        } else {
            selection.get(slot).unwrap_or(regular)
        };
        resolved.insert(slot.clone(), picked.clone());
    }
    resolved
}

/// Validates every resolved slot before compiling or modifying system fonts.
#[must_use]
pub fn validate_selection(
    selection: &FontSelection,
    weights: &BTreeMap<String, String>,
) -> ValidationSummary {
    let mut summary = ValidationSummary::default();
    let resolved = resolve_font_selection(&selection.paths, weights);
    if resolved.is_empty() {
        summary
            .errors
            .push("Choose a regular TrueType (.ttf) font to continue.".to_string());
        return summary;
    }

    let mut meta_cache: BTreeMap<PathBuf, FontMetadata> = BTreeMap::new();
    let mut seen_errors: BTreeMap<String, ()> = BTreeMap::new();

    for (slot, source_path) in resolved {
        if !source_path.exists() {
            summary.errors.push(format!(
                "Font file not found for '{}': {}",
                slot.replace('_', " "),
                source_path.display()
            ));
            continue;
        }
        let canon = source_path
            .canonicalize()
            .unwrap_or_else(|_| source_path.clone());
        let meta = if let Some(cached) = meta_cache.get(&canon) {
            cached.clone()
        } else {
            match inspect_font(&canon) {
                Ok(m) => {
                    meta_cache.insert(canon.clone(), m.clone());
                    m
                }
                Err(err) => {
                    let key = canon.display().to_string();
                    if seen_errors.insert(key, ()).is_none() {
                        summary.errors.push(err.to_string());
                    }
                    continue;
                }
            }
        };

        if meta.is_variable && slot != "variable" {
            let key = format!("var:{}", canon.display());
            if seen_errors.insert(key, ()).is_none() {
                summary.errors.push(
                    "Variable fonts can only be used for the Variable UI slot. Choose a static .ttf file for static weights."
                        .to_string(),
                );
            }
            continue;
        }

        let Some(system_filename) = weights.get(&slot) else {
            continue;
        };
        let Some(registry_name) = registry_name_for_slot(&slot) else {
            continue;
        };

        if meta.has_dsig {
            summary.warnings.push(format!(
                "{} contains a DSIG signature table; it will be stripped during identity compilation.",
                meta.full_name
            ));
        }

        summary.entries.push(FontPlanEntry {
            weight: slot.clone(),
            source_path: canon.clone(),
            source_label: selection
                .labels
                .get(&slot)
                .copied()
                .unwrap_or(SlotLabel::AutoDetected),
            system_filename: system_filename.clone(),
            registry_name: registry_name.to_string(),
            generated_filename: managed_filename(system_filename, Some(&canon)),
            family_name: meta.family_name,
            full_name: meta.full_name,
            weight_class: meta.weight_class,
            is_italic: meta.is_italic,
            is_variable: meta.is_variable,
        });
    }

    summary.warnings.sort();
    summary.warnings.dedup();
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfnt::test_helpers::build_synthetic_ttf;
    use tempfile::TempDir;

    #[test]
    fn auto_detects_family_weights_and_mono_siblings() {
        let dir = TempDir::new().expect("tempdir");
        let write = |name: &str, fam: &str, sub: &str, w: u16, it: bool, var: bool| {
            let bytes = build_synthetic_ttf(fam, sub, "TestFoundry", w, it, 1000, var);
            let p = dir.path().join(name);
            fs::write(&p, bytes).expect("write ttf");
            p
        };

        let reg = write("MySans-Regular.ttf", "MySans", "Regular", 400, false, false);
        let bold = write("MySans-Bold.ttf", "MySans", "Bold", 700, false, false);
        let italic = write("MySans-Italic.ttf", "MySans", "Italic", 400, true, false);
        let semi = write(
            "MySans-SemiBold.ttf",
            "MySans",
            "SemiBold",
            600,
            false,
            false,
        );
        let mono = write("MyMono-Regular.ttf", "MyMono", "Regular", 400, false, false);
        let mono_b = write("MyMono-Bold.ttf", "MyMono", "Bold", 700, false, false);
        let vf = write("MySans-VF.ttf", "MySans", "Regular", 400, false, true);

        let mut weights = BTreeMap::new();
        weights.insert("regular".into(), "segoeui.ttf".into());
        weights.insert("bold".into(), "segoeuib.ttf".into());
        weights.insert("italic".into(), "segoeuii.ttf".into());
        weights.insert("semibold".into(), "seguisb.ttf".into());
        weights.insert("variable".into(), "SegUIVar.ttf".into());
        weights.insert("consolas_regular".into(), "consola.ttf".into());
        weights.insert("consolas_bold".into(), "consolab.ttf".into());

        let mut sel = FontSelection::default();
        sel.load_folder(dir.path(), &weights).expect("load folder");

        assert_eq!(
            sel.paths.get("regular"),
            Some(&reg.canonicalize().expect("c"))
        );
        assert_eq!(
            sel.paths.get("bold"),
            Some(&bold.canonicalize().expect("c"))
        );
        assert_eq!(
            sel.paths.get("italic"),
            Some(&italic.canonicalize().expect("c"))
        );
        assert_eq!(
            sel.paths.get("semibold"),
            Some(&semi.canonicalize().expect("c"))
        );
        assert_eq!(
            sel.paths.get("variable"),
            Some(&vf.canonicalize().expect("c"))
        );
        assert_eq!(
            sel.paths.get("consolas_regular"),
            Some(&mono.canonicalize().expect("c"))
        );
        assert_eq!(
            sel.paths.get("consolas_bold"),
            Some(&mono_b.canonicalize().expect("c"))
        );

        let summary = validate_selection(&sel, &weights);
        assert!(summary.ok(), "errors: {:?}", summary.errors);
        assert_eq!(summary.entries.len(), weights.len());
    }

    #[test]
    fn rejects_variable_font_in_static_primary_slot() {
        let dir = TempDir::new().expect("tempdir");
        let vf = dir.path().join("Var.ttf");
        fs::write(
            &vf,
            build_synthetic_ttf("Var", "Regular", "F", 400, false, 1000, true),
        )
        .expect("write");
        let mut sel = FontSelection::default();
        let err = sel
            .set_primary_font(&vf, &BTreeMap::new())
            .expect_err("variable font should be rejected");
        assert!(err.contains("Variable fonts"));
    }
}
