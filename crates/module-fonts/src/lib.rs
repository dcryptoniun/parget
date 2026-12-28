#![forbid(unsafe_code)]
//! System font management for **Parget**.
//!
//! Provides pure-Rust TrueType (`sfnt`) binary inspection, donor identity cloning,
//! vertical line-metric normalization, authenticity verification, folder-aware
//! weight slot auto-detection, crash-safe backup/apply/restore planning, and a
//! curated catalog of open-source font families.

pub mod catalog;
pub mod detection;
pub mod sfnt;
pub mod targets;
pub mod workflow;

pub use catalog::{
    CuratedFontFamily, RemoteFontEntry, builtin_curated_families, catalog_cache_dir,
};
pub use detection::{
    FontPlanEntry, FontSelection, SlotLabel, ValidationSummary, detect_weight_overrides,
    resolve_font_selection, validate_selection,
};
pub use sfnt::{
    AuthenticitySpec, FontError, FontIdentity, FontMetadata, NameRecord, TtcHeader,
    apply_identity_bytes, build_system_font, inspect_font, inspect_font_bytes, inspect_ttc,
    is_authentic_font, read_font_identity, read_font_identity_bytes,
};
pub use targets::{
    CONSOLAS_WEIGHTS, FONT_SUBSTITUTES_APPLY, FONT_SUBSTITUTES_DELETE_ON_RESTORE,
    FONT_SUBSTITUTES_RESTORE, FontRuntimePaths, FontWeightSlot, MANAGED_FONT_SUFFIX,
    MONO_COMPANION_FILES, REGIONAL_TARGET_FILES, STATIC_WEIGHTS, UI_COMPANION_FILES,
    VARIABLE_WEIGHTS, WPC_REGISTRY_NAMES, default_registry_targets, get_existing_mono_companions,
    get_existing_regional_targets, get_existing_ui_companions, get_system_weights,
    managed_filename, registry_name_for_slot, weight_target,
};
pub use workflow::{
    FontActionRecord, FontInstallState, FontWorkflow, InstalledFontEntry, ManagedFontState,
    OperationResult, PreflightReport, apply_font_substitutes, check_pending_reboot_ops,
    refresh_font_cache_best_effort, restore_font_substitutes, sha256_file,
};
