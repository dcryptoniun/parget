#![forbid(unsafe_code)]
//! Core primitives for **Parget** (`com.mayank.parget` / MSIX: `mayank.parget`).
//!
//! Includes centralized branding constants, configuration schemas, profile automation,
//! IPC protocol, `.pg*` archive packaging/validation, Mozilla Fluent localization,
//! community registry models, and Ed25519/SHA-256 runtime update verification.

pub mod branding;
pub mod config;
pub mod error;
pub mod i18n;
pub mod ipc;
pub mod ipc_transport;
pub mod package;
pub mod palette;
pub mod registry;
pub mod shell_config;
pub mod suite;
pub mod updater;

pub use branding::{
    APP_NAME, CLI_BINARY, COMMUNITY_REGISTRY_REPO, LEAD_DEVELOPER, MSIX_IDENTITY, PACKAGE_ID,
    PALETTE_HOTKEY, PANIC_HOTKEY, PROGID_PREFIX, PackageKind, SCREENSAVER_BINARY, STUDIO_NAME,
    TAGLINE,
};
pub use config::{
    AccessibilityConfig, DockConfig, DockMode, GpuPreference, IslandConfig, IslandMode,
    LockscreenConfig, MultiMonitorMode, PargetConfig, Profile, ProfileTrigger, SmartPauseRules,
    SurfaceMaterial, SystemFontsConfig, ThemeConfig, UiMode, WallpaperAdjustments, WallpaperConfig,
    WallpaperFit, WallpaperPlaylist, WidgetConfig,
};
pub use error::{PargetError, Result};
pub use i18n::Localizer;
pub use ipc::{IpcCommand, IpcEvent, IpcResponse};
pub use ipc_transport::{
    DEFAULT_IPC_PORT, IpcEnvelope, IpcServer, IpcSession, default_ipc_state_path, send_ipc_command,
    try_send_default,
};
pub use package::{
    Capability, CapabilityRisk, PackageInfo, PackageManifest, SettingSchema, ValidationReport,
    build_package, extract_package, inspect_package, validate_package,
};
pub use palette::{
    PaletteAction, PaletteEngine, PaletteItem, fuzzy_score, try_unit_conversion, try_web_bang,
};
pub use registry::{RegistryEntry, RegistryIndex, RegistryQuery};
pub use shell_config::{
    AmbientSceneConfig, AppFilterMode, AppListViewMode, ColorTagDef, DockPosition, FlyoutLayout,
    FlyoutPosition, FlyoutThemeMode, IndicatorFlyoutConfig, IndicatorPosition, IslandPosition,
    PowerAction, PowerFlyoutConfig, QuickFolderKind, SceneClockStyle, StartMenuConfig,
    StartMenuLayout, StartMenuPosition, StartPinEntry, WindowTilingConfig,
};
pub use suite::{AppliedSuite, SuiteBundle, apply_suite_pack, export_suite_pack};
pub use updater::{
    RollbackTracker, UpdateArtifact, UpdateChannel, UpdateManifest, compare_versions,
    sign_manifest, verify_artifact_sha256, verify_manifest_signature,
};
