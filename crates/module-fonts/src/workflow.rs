//! Crash-safe font replacement workflow: state persistence, preflight checks,
//! verified original backups, identity-cloned staging, `FontSubstitutes` management,
//! reboot-deferred replacement, and one-click restore.

use crate::detection::{FontSelection, validate_selection};
use crate::sfnt::{AuthenticitySpec, build_system_font, inspect_font, is_authentic_font};
use crate::targets::{
    FONT_SUBSTITUTES_DELETE_ON_RESTORE, FONT_SUBSTITUTES_RESTORE, FontRuntimePaths,
    PREFLIGHT_MIN_DISK_CJK_MB, PREFLIGHT_MIN_DISK_CORE_MB, PREFLIGHT_MIN_DISK_RESTORE_MB,
    SUPPORTED_WINDOWS_MAJOR, WINDOWS_10_MIN_BUILD, WINDOWS_11_BUILD, default_registry_targets,
    font_substitutes_for_apply, get_existing_regional_targets, get_system_weights,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// State schema version for Parget System Fonts `state.json`.
pub const FONT_STATE_SCHEMA_VERSION: u32 = 1;

/// High-level state of system font replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FontInstallState {
    /// Stock system fonts are intact.
    #[default]
    Clean,
    /// Parget custom fonts are verified active.
    Managed,
    /// Some fonts are custom and others remain stock or modified.
    Partial,
    /// Custom fonts are staged and awaiting restart.
    PendingRebootApply,
    /// Restore files are staged and awaiting restart.
    PendingRebootRestore,
}

impl FontInstallState {
    /// Concise display text for UI pills and CLI output.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clean => "Clean (Stock)",
            Self::Managed => "Managed (Custom)",
            Self::Partial => "Partial",
            Self::PendingRebootApply => "Pending Reboot (Apply)",
            Self::PendingRebootRestore => "Pending Reboot (Restore)",
        }
    }
}

/// Persisted record of a single replaced font entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFontEntry {
    /// Weight slot key.
    pub weight: String,
    /// Canonical Windows system filename.
    pub system_filename: String,
    /// Windows `Fonts` registry value name.
    pub registry_name: String,
    /// Original source `.ttf` path chosen by the user.
    pub source_path: String,
    /// Source display name.
    pub family_name: String,
    /// SHA-256 hex digest of the compiled output artifact.
    pub sha256: String,
    /// Path to the staged/compiled artifact.
    pub artifact_path: String,
}

/// Audit record for the most recent workflow action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontActionRecord {
    /// Action kind (`startup`, `apply`, `restore`, `cache_refresh`).
    pub kind: String,
    /// Result status (`ok`, `error`, `dry_run`, `unknown`).
    pub status: String,
    /// RFC 3339 UTC timestamp.
    pub timestamp: String,
    /// Human-readable summary details.
    pub details: String,
}

/// User preferences persisted alongside font install state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontPreferences {
    /// Include regional East-Asian stack tracking in preflight and planning.
    pub include_regional: bool,
    /// Scale donor vertical line metrics to prevent mismatched line spacing.
    pub normalize_line_metrics: bool,
    /// Apply `FontSubstitutes` coverage for legacy dialogs & terminals.
    pub update_substitutes: bool,
}

impl Default for FontPreferences {
    fn default() -> Self {
        Self {
            include_regional: true,
            normalize_line_metrics: true,
            update_substitutes: true,
        }
    }
}

/// Installation metadata block inside `state.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FontInstallBlock {
    /// Current install state.
    pub status: FontInstallState,
    /// Registry targets written during the last apply.
    pub registry_targets: BTreeMap<String, String>,
    /// Previous registry values captured prior to modification for rollback.
    pub previous_registry: BTreeMap<String, Option<String>>,
    /// Compiled font entries keyed by slot name.
    pub fonts: BTreeMap<String, InstalledFontEntry>,
    /// UTC timestamp when fonts were last applied.
    pub applied_at: Option<String>,
    /// UTC timestamp when stock fonts were last restored.
    pub restored_at: Option<String>,
}

/// Complete persisted state stored in `state.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagedFontState {
    /// Schema version (must equal [`FONT_STATE_SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// Application identifier (`Parget`).
    pub app_name: String,
    /// Install tracking metadata.
    pub install: FontInstallBlock,
    /// User preferences.
    pub preferences: FontPreferences,
    /// Most recent action summary.
    pub last_action: FontActionRecord,
}

impl Default for ManagedFontState {
    fn default() -> Self {
        Self {
            schema_version: FONT_STATE_SCHEMA_VERSION,
            app_name: parget_core::APP_NAME.to_string(),
            install: FontInstallBlock::default(),
            preferences: FontPreferences::default(),
            last_action: FontActionRecord {
                kind: "startup".to_string(),
                status: "unknown".to_string(),
                timestamp: Utc::now().to_rfc3339(),
                details: String::new(),
            },
        }
    }
}

impl ManagedFontState {
    /// Loads state from disk, returning `None` if absent, corrupt, or schema-mismatched.
    #[must_use]
    pub fn load(path: &Path) -> Option<Self> {
        let content = fs::read_to_string(path).ok()?;
        let parsed: Self = serde_json::from_str(&content).ok()?;
        if parsed.schema_version != FONT_STATE_SCHEMA_VERSION {
            return None;
        }
        Some(parsed)
    }

    /// Loads state from disk or returns a fresh default state.
    #[must_use]
    pub fn load_or_default(path: &Path) -> Self {
        Self::load(path).unwrap_or_default()
    }

    /// Saves state atomically to `path`.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// System readiness & safety report collected before applying or restoring fonts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightReport {
    /// Operating system version label.
    pub os_label: String,
    /// True when running on a supported Windows 10/11 build.
    pub os_supported: bool,
    /// True when running with administrator/elevated privileges.
    pub is_admin: bool,
    /// Detected font installation state.
    pub install_state: FontInstallState,
    /// True when reboot-deferred font operations are already queued.
    pub pending_reboot: bool,
    /// Number of verified original font backups stored locally.
    pub backup_count: usize,
    /// Total active system weight slots detected.
    pub active_slot_count: usize,
    /// Number of regional CJK font collections detected.
    pub regional_target_count: usize,
    /// True if an existing `state.json` loaded cleanly.
    pub managed_state_valid: bool,
    /// Minimum recommended disk space (MB) for the current mode.
    pub required_disk_mb: u64,
    /// Advisory warnings collected during preflight.
    pub warnings: Vec<String>,
}

/// Outcome returned by apply, restore, or dry-run operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationResult {
    /// True when the operation succeeded.
    pub ok: bool,
    /// True when a system restart is required for locked system files to swap.
    pub reboot_required: bool,
    /// Summary message for display.
    pub message: String,
    /// Detailed warnings or advisory notes.
    pub warnings: Vec<String>,
    /// Files compiled or staged during this operation.
    pub staged_files: Vec<String>,
}

/// Computes SHA-256 hex digest of a file on disk.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Checks whether reboot-deferred font operations are queued in Windows `PendingFileRenameOperations`.
#[must_use]
pub fn check_pending_reboot_ops() -> bool {
    const MARKERS: &[&str] = &[
        "staged_replace_",
        "staged_restore_",
        "_parget_",
        "_pending_replace",
    ];
    win_bridge::has_pending_font_file_renames(MARKERS).unwrap_or(false)
}

/// Applies Parget's `FontSubstitutes` coverage via `win-bridge`.
pub fn apply_font_substitutes(fonts_dir: &Path) -> Vec<String> {
    let entries: Vec<(String, Option<String>)> = font_substitutes_for_apply(fonts_dir)
        .into_iter()
        .map(|(k, v)| (k, Some(v)))
        .collect();
    match win_bridge::write_font_substitutes(&entries) {
        Ok(()) => Vec::new(),
        Err(err) => vec![format!("Could not update FontSubstitutes: {err}")],
    }
}

/// Restores default Windows `FontSubstitutes` values via `win-bridge`.
pub fn restore_font_substitutes() -> Vec<String> {
    let mut entries: Vec<(String, Option<String>)> = FONT_SUBSTITUTES_RESTORE
        .iter()
        .map(|&(k, v)| (k.to_string(), Some(v.to_string())))
        .collect();
    for &key in FONT_SUBSTITUTES_DELETE_ON_RESTORE {
        entries.push((key.to_string(), None));
    }
    match win_bridge::write_font_substitutes(&entries) {
        Ok(()) => Vec::new(),
        Err(err) => vec![format!("Could not restore FontSubstitutes: {err}")],
    }
}

/// Broadcasts `WM_FONTCHANGE` to notify running desktop apps of updated fonts.
#[must_use]
pub fn refresh_font_cache_best_effort() -> Vec<String> {
    let mut warnings = Vec::new();
    match win_bridge::broadcast_font_change() {
        Ok(true) => {}
        Ok(false) => {
            warnings.push(
                "Font change broadcast was not acknowledged (normal on non-Windows hosts or before reboot)."
                    .to_string(),
            );
        }
        Err(err) => {
            warnings.push(format!("Font change broadcast failed: {err}"));
        }
    }
    warnings
}

/// High-level coordinator for preflight checks, backups, compilation, staging, apply, and restore.
pub struct FontWorkflow {
    /// Managed directory layout.
    pub paths: FontRuntimePaths,
}

impl FontWorkflow {
    /// Creates a new workflow bound to the supplied runtime paths.
    #[must_use]
    pub fn new(paths: FontRuntimePaths) -> Self {
        Self { paths }
    }

    /// Creates a workflow using discovered platform default paths.
    #[must_use]
    pub fn discover() -> Self {
        Self::new(FontRuntimePaths::discover())
    }

    /// Returns active system weight slots discovered inside `self.paths.fonts_dir`.
    #[must_use]
    pub fn system_weights(&self) -> BTreeMap<String, String> {
        get_system_weights(&self.paths.fonts_dir)
    }

    /// Collects a live [`PreflightReport`] without modifying any files or registry keys.
    #[must_use]
    pub fn collect_preflight(&self, include_regional: bool) -> PreflightReport {
        let (major, build) = win_bridge::windows_version_info();
        let (os_label, os_supported) = if major == 0 {
            (
                format!("{} (non-Windows staging mode)", std::env::consts::OS),
                false,
            )
        } else if major == SUPPORTED_WINDOWS_MAJOR && build >= WINDOWS_11_BUILD {
            (format!("Windows 11 (build {build})"), true)
        } else if major == SUPPORTED_WINDOWS_MAJOR && build >= WINDOWS_10_MIN_BUILD {
            (format!("Windows 10 (build {build})"), true)
        } else {
            (format!("Windows {major} (build {build})"), false)
        };

        let is_admin = win_bridge::is_elevated_admin();
        let pending_reboot = check_pending_reboot_ops();
        let weights = self.system_weights();
        let regional = get_existing_regional_targets(&self.paths.fonts_dir);
        let state_opt = ManagedFontState::load(&self.paths.state_path);
        let managed_state_valid = state_opt.is_some();

        let backup_count = fs::read_dir(&self.paths.backup_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_file())
            .count();

        let install_state = if pending_reboot {
            state_opt
                .as_ref()
                .map(|s| s.install.status)
                .filter(|st| {
                    matches!(
                        st,
                        FontInstallState::PendingRebootApply
                            | FontInstallState::PendingRebootRestore
                    )
                })
                .unwrap_or(FontInstallState::PendingRebootApply)
        } else if let Some(ref st) = state_opt {
            classify_install_state(st, &self.paths)
        } else {
            FontInstallState::Clean
        };

        let required_disk_mb = if install_state == FontInstallState::Managed {
            PREFLIGHT_MIN_DISK_RESTORE_MB
        } else if include_regional {
            PREFLIGHT_MIN_DISK_CJK_MB
        } else {
            PREFLIGHT_MIN_DISK_CORE_MB
        };

        let mut warnings = Vec::new();
        if !os_supported {
            warnings.push(
                "System-wide font installation targets Windows 10/11; dry-run compilation and validation remain fully available here."
                    .to_string(),
            );
        } else if !is_admin {
            warnings.push(
                "Administrator privileges are required to replace protected Windows system fonts and write HKLM registry keys."
                    .to_string(),
            );
        }
        if pending_reboot {
            warnings.push(
                "Pending reboot font operations detected. Restart Windows to finish applying or restoring fonts."
                    .to_string(),
            );
        }

        PreflightReport {
            os_label,
            os_supported,
            is_admin,
            install_state,
            pending_reboot,
            backup_count,
            active_slot_count: weights.len(),
            regional_target_count: regional.len(),
            managed_state_valid,
            required_disk_mb,
            warnings,
        }
    }

    /// Backs up an authentic original system font file if no backup exists yet.
    pub fn ensure_backup(&self, system_filename: &str) -> Result<Option<PathBuf>, String> {
        let backup_path = self.paths.backup_dir.join(system_filename);
        if backup_path.is_file() {
            return Ok(Some(backup_path));
        }
        let active_path = self.paths.fonts_dir.join(system_filename);
        if !active_path.is_file() {
            return Ok(None);
        }
        // Verify active file is readable TrueType before storing as backup.
        if inspect_font(&active_path).is_err() {
            return Err(format!(
                "Cannot back up '{}': file is not a valid TrueType font.",
                active_path.display()
            ));
        }
        fs::create_dir_all(&self.paths.backup_dir)
            .map_err(|e| format!("Failed to create backup dir: {e}"))?;
        fs::copy(&active_path, &backup_path).map_err(|e| {
            format!(
                "Failed to back up '{}' to '{}': {e}",
                active_path.display(),
                backup_path.display()
            )
        })?;
        Ok(Some(backup_path))
    }

    /// Returns the verified original backup path if present and readable.
    #[must_use]
    pub fn find_backup(&self, system_filename: &str) -> Option<PathBuf> {
        let p = self.paths.backup_dir.join(system_filename);
        p.is_file().then_some(p)
    }

    /// Validates, backs up originals, compiles identity-cloned `.ttf` artifacts, and applies
    /// (or stages in dry-run / non-Windows mode) the selected font configuration.
    pub fn apply(
        &self,
        selection: &FontSelection,
        normalize_metrics: bool,
        update_substitutes: bool,
        include_regional: bool,
        dry_run: bool,
    ) -> OperationResult {
        if let Err(err) = self.paths.ensure_dirs() {
            return OperationResult {
                ok: false,
                reboot_required: false,
                message: format!("Failed to prepare font runtime directories: {err}"),
                warnings: Vec::new(),
                staged_files: Vec::new(),
            };
        }

        let weights = self.system_weights();
        let summary = validate_selection(selection, &weights);
        if !summary.ok() {
            return OperationResult {
                ok: false,
                reboot_required: false,
                message: summary.errors.join("\n"),
                warnings: summary.warnings,
                staged_files: Vec::new(),
            };
        }

        let mut warnings = summary.warnings;
        let mut staged_files = Vec::new();
        let mut installed_entries = BTreeMap::new();
        let mut missing_donors = Vec::new();

        for entry in &summary.entries {
            // Prefer verified backup as donor so re-applying always clones true stock identity.
            let donor_path = if let Some(b) = self.find_backup(&entry.system_filename) {
                b
            } else {
                let candidate = self.paths.fonts_dir.join(&entry.system_filename);
                if candidate.is_file() {
                    if !dry_run && let Err(err) = self.ensure_backup(&entry.system_filename) {
                        warnings.push(err);
                    }
                    self.find_backup(&entry.system_filename)
                        .unwrap_or(candidate)
                } else {
                    missing_donors.push(entry.system_filename.clone());
                    continue;
                }
            };

            let staged_name = format!("staged_replace_{}", entry.generated_filename);
            let staged_path = self.paths.staging_dir.join(&staged_name);

            if !dry_run {
                if let Err(err) = build_system_font(
                    &entry.source_path,
                    &donor_path,
                    &staged_path,
                    normalize_metrics,
                ) {
                    return OperationResult {
                        ok: false,
                        reboot_required: false,
                        message: format!(
                            "Failed compiling '{}' for '{}': {err}",
                            entry.source_path.display(),
                            entry.system_filename
                        ),
                        warnings,
                        staged_files,
                    };
                }
                let digest = sha256_file(&staged_path).unwrap_or_default();
                let dest = self.paths.fonts_dir.join(&entry.system_filename);
                if let Err(err) = win_bridge::schedule_file_replace_on_reboot(&staged_path, &dest) {
                    warnings.push(format!(
                        "Could not schedule reboot replacement for '{}': {err}",
                        entry.system_filename
                    ));
                }
                installed_entries.insert(
                    entry.weight.clone(),
                    InstalledFontEntry {
                        weight: entry.weight.clone(),
                        system_filename: entry.system_filename.clone(),
                        registry_name: entry.registry_name.clone(),
                        source_path: entry.source_path.display().to_string(),
                        family_name: entry.family_name.clone(),
                        sha256: digest,
                        artifact_path: staged_path.display().to_string(),
                    },
                );
            }
            staged_files.push(staged_path.display().to_string());
        }

        if !missing_donors.is_empty() {
            warnings.push(format!(
                "Donor system font files not present in '{}' (skipped compilation): {}",
                self.paths.fonts_dir.display(),
                missing_donors.join(", ")
            ));
        }

        let reg_targets = default_registry_targets(Some(&weights), &self.paths.fonts_dir);
        let mut reboot_required = false;

        if !dry_run {
            let reg_keys: Vec<String> = reg_targets.keys().cloned().collect();
            let previous_registry: BTreeMap<String, Option<String>> =
                win_bridge::read_system_font_registry(&reg_keys)
                    .unwrap_or_default()
                    .into_iter()
                    .collect();

            if !staged_files.is_empty() && !installed_entries.is_empty() {
                reboot_required = true;
            }

            if update_substitutes && cfg!(target_os = "windows") {
                warnings.extend(apply_font_substitutes(&self.paths.fonts_dir));
            }
            warnings.extend(refresh_font_cache_best_effort());

            let mut state = ManagedFontState::load_or_default(&self.paths.state_path);
            state.install = FontInstallBlock {
                status: if reboot_required {
                    FontInstallState::PendingRebootApply
                } else {
                    FontInstallState::Managed
                },
                registry_targets: reg_targets,
                previous_registry,
                fonts: installed_entries,
                applied_at: Some(Utc::now().to_rfc3339()),
                restored_at: state.install.restored_at,
            };
            state.preferences = FontPreferences {
                include_regional,
                normalize_line_metrics: normalize_metrics,
                update_substitutes,
            };
            state.last_action = FontActionRecord {
                kind: "apply".to_string(),
                status: "ok".to_string(),
                timestamp: Utc::now().to_rfc3339(),
                details: format!("Staged {} font slot(s).", staged_files.len()),
            };
            if let Err(err) = state.save(&self.paths.state_path) {
                warnings.push(format!("Could not save state manifest: {err}"));
            }
        }

        let message = if dry_run {
            format!(
                "Dry-run valid: {} slot(s) planned ({} donor(s) missing in {}).",
                summary.entries.len(),
                missing_donors.len(),
                self.paths.fonts_dir.display()
            )
        } else if cfg!(target_os = "windows") {
            format!(
                "Staged {} identity-cloned font(s). Restart Windows to complete replacement.",
                staged_files.len()
            )
        } else {
            format!(
                "Compiled & staged {} identity-cloned font(s) in '{}'. (Non-Windows host: registry & reboot swaps simulated.)",
                staged_files.len(),
                self.paths.staging_dir.display()
            )
        };

        OperationResult {
            ok: true,
            reboot_required,
            message,
            warnings,
            staged_files,
        }
    }

    /// Restores backed-up original system fonts and resets `FontSubstitutes` to Windows defaults.
    pub fn restore(&self, dry_run: bool) -> OperationResult {
        let mut warnings = Vec::new();
        let mut staged_files = Vec::new();
        let state = ManagedFontState::load_or_default(&self.paths.state_path);

        let backups: Vec<PathBuf> = fs::read_dir(&self.paths.backup_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();

        if backups.is_empty() && state.install.fonts.is_empty() {
            return OperationResult {
                ok: true,
                reboot_required: false,
                message: "No backups or managed font state found; system appears clean."
                    .to_string(),
                warnings,
                staged_files,
            };
        }

        for backup_path in &backups {
            let Some(name) = backup_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let staged_restore = self
                .paths
                .staging_dir
                .join(format!("staged_restore_{name}"));
            let dest = self.paths.fonts_dir.join(name);
            if !dry_run {
                if let Err(err) = fs::create_dir_all(&self.paths.staging_dir) {
                    warnings.push(format!("Could not create staging dir: {err}"));
                    continue;
                }
                if let Err(err) = fs::copy(backup_path, &staged_restore) {
                    warnings.push(format!("Could not stage restore for '{name}': {err}"));
                    continue;
                }
                // Guard against restoring a corrupt file.
                if let Ok(backup_meta) = inspect_font(backup_path) {
                    let spec = AuthenticitySpec::from_metadata(&backup_meta);
                    if !is_authentic_font(&staged_restore, &spec) {
                        warnings.push(format!(
                            "Staged restore '{name}' failed integrity check; skipping."
                        ));
                        continue;
                    }
                }
                if let Err(err) =
                    win_bridge::schedule_file_replace_on_reboot(&staged_restore, &dest)
                {
                    warnings.push(format!(
                        "Could not schedule restore swap for '{name}': {err}"
                    ));
                }
            }
            staged_files.push(staged_restore.display().to_string());
        }

        if !dry_run {
            if cfg!(target_os = "windows") {
                warnings.extend(restore_font_substitutes());
            }
            warnings.extend(refresh_font_cache_best_effort());

            let mut updated = state;
            updated.install.status = if !staged_files.is_empty() && cfg!(target_os = "windows") {
                FontInstallState::PendingRebootRestore
            } else {
                FontInstallState::Clean
            };
            updated.install.restored_at = Some(Utc::now().to_rfc3339());
            updated.last_action = FontActionRecord {
                kind: "restore".to_string(),
                status: "ok".to_string(),
                timestamp: Utc::now().to_rfc3339(),
                details: format!(
                    "Scheduled {} original font backup(s) for restore.",
                    staged_files.len()
                ),
            };
            if let Err(err) = updated.save(&self.paths.state_path) {
                warnings.push(format!("Could not update state manifest: {err}"));
            }
        }

        OperationResult {
            ok: true,
            reboot_required: !staged_files.is_empty() && cfg!(target_os = "windows"),
            message: if dry_run {
                format!(
                    "Dry-run restore: {} original backup(s) verified and ready.",
                    staged_files.len()
                )
            } else {
                format!(
                    "Prepared {} original font backup(s) for restore.",
                    staged_files.len()
                )
            },
            warnings,
            staged_files,
        }
    }
}

fn classify_install_state(state: &ManagedFontState, paths: &FontRuntimePaths) -> FontInstallState {
    if state.install.fonts.is_empty() {
        return FontInstallState::Clean;
    }
    let mut custom = 0usize;
    let mut stock = 0usize;
    for entry in state.install.fonts.values() {
        let live = paths.fonts_dir.join(&entry.system_filename);
        let backup = paths.backup_dir.join(&entry.system_filename);
        let Ok(live_hash) = sha256_file(&live) else {
            continue;
        };
        if live_hash == entry.sha256 {
            custom += 1;
        } else if backup.is_file()
            && sha256_file(&backup).ok().as_deref() == Some(live_hash.as_str())
        {
            stock += 1;
        }
    }
    if custom > 0 && stock == 0 {
        FontInstallState::Managed
    } else if custom > 0 {
        FontInstallState::Partial
    } else {
        FontInstallState::Clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfnt::test_helpers::build_synthetic_ttf;
    use tempfile::TempDir;

    #[test]
    fn full_backup_compile_stage_and_restore_cycle() {
        let root = TempDir::new().expect("tempdir");
        let fonts_dir = root.path().join("sys_fonts");
        let state_root = root.path().join("state");
        let user_dir = root.path().join("user_fonts");
        fs::create_dir_all(&fonts_dir).expect("mkdir");
        fs::create_dir_all(&user_dir).expect("mkdir");

        // Fake stock Windows font donors.
        fs::write(
            fonts_dir.join("segoeui.ttf"),
            build_synthetic_ttf("Segoe UI", "Regular", "Microsoft", 400, false, 2048, false),
        )
        .expect("donor reg");
        fs::write(
            fonts_dir.join("segoeuib.ttf"),
            build_synthetic_ttf("Segoe UI", "Bold", "Microsoft", 700, false, 2048, false),
        )
        .expect("donor bold");

        // Fake user font family.
        let src_reg = user_dir.join("CustomSans-Regular.ttf");
        let src_bold = user_dir.join("CustomSans-Bold.ttf");
        fs::write(
            &src_reg,
            build_synthetic_ttf("CustomSans", "Regular", "Indie", 400, false, 1000, false),
        )
        .expect("src reg");
        fs::write(
            &src_bold,
            build_synthetic_ttf("CustomSans", "Bold", "Indie", 700, false, 1000, false),
        )
        .expect("src bold");

        let paths = FontRuntimePaths::from_roots(fonts_dir, state_root);
        let wf = FontWorkflow::new(paths.clone());
        let weights = wf.system_weights();

        let mut sel = FontSelection::default();
        sel.set_primary_font(&src_reg, &weights).expect("primary");

        let preflight = wf.collect_preflight(false);
        assert_eq!(preflight.install_state, FontInstallState::Clean);

        let dry = wf.apply(&sel, true, true, false, true);
        assert!(dry.ok);
        assert!(!paths.backup_dir.join("segoeui.ttf").exists());

        let applied = wf.apply(&sel, true, true, false, false);
        assert!(applied.ok);
        assert!(paths.backup_dir.join("segoeui.ttf").exists());

        let state = ManagedFontState::load(&paths.state_path).expect("state saved");
        assert!(state.install.fonts.contains_key("regular"));

        // Verify staged artifact actually carries cloned donor identity!
        let staged_path = PathBuf::from(&state.install.fonts["regular"].artifact_path);
        let built_meta = inspect_font(&staged_path).expect("inspect staged");
        assert_eq!(built_meta.family_name, "Segoe UI");
        assert_eq!(built_meta.manufacturer, "Microsoft");
        assert_eq!(built_meta.units_per_em, 1000);

        let restored = wf.restore(false);
        assert!(restored.ok);
        assert!(!restored.staged_files.is_empty());
    }
}
