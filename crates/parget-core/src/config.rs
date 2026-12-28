//! Complete configuration schema, profiles, and automation rules for Parget.

use crate::branding::{APP_NAME, COMMUNITY_REGISTRY_REPO, PACKAGE_ID};
use crate::error::{PargetError, Result};
use crate::updater::UpdateChannel;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Surface rendering material used across Island, Dock, and Widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SurfaceMaterial {
    /// Fully transparent surface.
    Transparent,
    /// Soft Gaussian backdrop blur.
    Blur,
    /// Windows Acrylic translucent blur with noise grain.
    #[default]
    Acrylic,
    /// Windows 11 Mica wallpaper-tinted material.
    Mica,
    /// Opaque solid surface (battery saver / high contrast).
    Solid,
}

/// Control Hub interface mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    /// Visual cards, presets, and one-click toggles.
    #[default]
    Simple,
    /// Raw spring physics, TOML editor, and per-monitor rules.
    Power,
}

/// Live Island resting mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum IslandMode {
    /// Hidden until hover (OLED burn-in protection).
    Hidden,
    /// Compact pill showing media/status indicators.
    #[default]
    Compact,
    /// Thin status line over maximized windows.
    ThinLine,
}

/// Dock / Taskbar layout mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DockMode {
    /// Floating macOS-style Glass Dock with spring magnification.
    #[default]
    GlassDock,
    /// Full-width modern taskbar.
    ModernTaskbar,
    /// Linux-style top status bar (YASB-style).
    TopBar,
}

/// Multi-monitor wallpaper spanning mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MultiMonitorMode {
    /// Independent wallpaper per display.
    #[default]
    Independent,
    /// Single wallpaper spanned across the virtual desktop.
    Span,
    /// Same wallpaper duplicated on all displays.
    Duplicate,
}

/// Accessibility preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccessibilityConfig {
    /// Snap springs immediately and suppress motion-heavy transitions.
    pub reduce_motion: bool,
    /// Use high-contrast solid surfaces and crisp borders.
    pub high_contrast: bool,
    /// Mirror layouts for right-to-left locales.
    pub rtl: bool,
    /// UI font scale factor (0.8 - 1.8).
    pub text_scale: f32,
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self {
            reduce_motion: false,
            high_contrast: false,
            rtl: false,
            text_scale: 1.0,
        }
    }
}

/// Global design tokens (`.pgtheme` payload).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    /// Theme display name.
    pub name: String,
    /// Background hex color.
    pub bg_hex: String,
    /// Elevated surface hex color.
    pub surface_hex: String,
    /// Primary accent hex color.
    pub accent_hex: String,
    /// Secondary accent hex color.
    pub accent_secondary_hex: String,
    /// Foreground text hex color.
    pub text_hex: String,
    /// Default backdrop material.
    pub material: SurfaceMaterial,
    /// Corner radius in logical pixels.
    pub corner_radius: f32,
    /// Default spring stiffness.
    pub spring_stiffness: f32,
    /// Default spring damping.
    pub spring_damping: f32,
    /// Default spring mass.
    pub spring_mass: f32,
    /// Preferred font family.
    pub font_family: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            name: "Obsidian Sky".to_string(),
            bg_hex: "#0B0E17".to_string(),
            surface_hex: "#1E263B".to_string(),
            accent_hex: "#38BDF8".to_string(),
            accent_secondary_hex: "#818CF8".to_string(),
            text_hex: "#E2E8F0".to_string(),
            material: SurfaceMaterial::Acrylic,
            corner_radius: 14.0,
            spring_stiffness: 340.0,
            spring_damping: 26.0,
            spring_mass: 1.0,
            font_family: "Segoe UI Variable".to_string(),
        }
    }
}

/// Live Island module configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandConfig {
    /// Enable Live Island overlay.
    pub enabled: bool,
    /// Resting mode when no notification/interaction is active.
    pub mode: IslandMode,
    /// Automatically hide after inactivity for OLED protection.
    pub oled_auto_hide: bool,
    /// Inactivity delay in seconds before hiding.
    pub auto_hide_seconds: u32,
    /// Show thin line when foreground window is maximized.
    pub thin_line_on_maximized: bool,
    /// Enable media controller & audio visualizer.
    pub module_media: bool,
    /// Enable WinRT notifications via sparse MSIX.
    pub module_notifications: bool,
    /// Enable Volume/Brightness/Mic/Bluetooth HUD.
    pub module_hud: bool,
    /// Enable Clipboard history module.
    pub module_clipboard: bool,
    /// Enable drag-and-drop File Shelf module.
    pub module_file_shelf: bool,
    /// Enable Pomodoro timer module.
    pub module_pomodoro: bool,
    /// Enable Quick Notes module.
    pub module_notes: bool,
    /// Horizontal offset from center in pixels.
    pub offset_x: f32,
    /// Vertical offset from top edge in pixels.
    pub offset_y: f32,
    /// Screen anchor location.
    pub position: crate::shell_config::IslandPosition,
    /// Width scale multiplier (`0.75..=1.5`).
    pub width_scale: f32,
    /// Height scale multiplier (`0.75..=1.5`).
    pub height_scale: f32,
    /// Corner radius override (`4.0..=32.0`).
    pub corner_radius: f32,
    /// Surface opacity (`0.3..=1.0`).
    pub opacity: f32,
    /// Show live audio visualizer bars inside compact/expanded Island.
    pub show_visualizer: bool,
    /// Show subtle clock inside idle Island.
    pub show_clock_when_idle: bool,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: IslandMode::Compact,
            oled_auto_hide: false,
            auto_hide_seconds: 8,
            thin_line_on_maximized: true,
            module_media: true,
            module_notifications: true,
            module_hud: true,
            module_clipboard: true,
            module_file_shelf: true,
            module_pomodoro: true,
            module_notes: true,
            offset_x: 0.0,
            offset_y: 8.0,
            position: crate::shell_config::IslandPosition::TopCenter,
            width_scale: 1.0,
            height_scale: 1.0,
            corner_radius: 19.0,
            opacity: 0.94,
            show_visualizer: true,
            show_clock_when_idle: true,
        }
    }
}

/// Context-aware surface materials for Dock/Taskbar (TranslucentTB parity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ContextualMaterials {
    /// When desktop is visible (no maximized window).
    pub desktop: SurfaceMaterial,
    /// When a window is maximized on the monitor.
    pub maximized: SurfaceMaterial,
    /// When Start Menu / Search is open.
    pub start_open: SurfaceMaterial,
    /// When running on battery power.
    pub on_battery: SurfaceMaterial,
}

impl Default for ContextualMaterials {
    fn default() -> Self {
        Self {
            desktop: SurfaceMaterial::Transparent,
            maximized: SurfaceMaterial::Blur,
            start_open: SurfaceMaterial::Acrylic,
            on_battery: SurfaceMaterial::Solid,
        }
    }
}

/// Glass Dock / Modern Taskbar / Top Bar configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    /// Enable custom Dock/Taskbar/TopBar.
    pub enabled: bool,
    /// Layout mode.
    pub mode: DockMode,
    /// Screen edge anchor (`bottom`, `top`, `left`, `right`).
    pub position: crate::shell_config::DockPosition,
    /// Whether to hide stock `Shell_TrayWnd` (always guarded by `TaskbarGuard`).
    pub hide_stock_taskbar: bool,
    /// Base icon size in logical pixels.
    pub icon_size: f32,
    /// Spring magnification multiplier (1.0 = disabled, up to 2.0).
    pub magnification: f32,
    /// Gap between adjacent dock icons in logical pixels.
    pub icon_gap_px: f32,
    /// Inner container padding in logical pixels.
    pub padding_px: f32,
    /// Corner radius in logical pixels.
    pub corner_radius: f32,
    /// Surface opacity (`0.2..=1.0`).
    pub opacity: f32,
    /// Show running indicator dots under active apps.
    pub show_running_dot: bool,
    /// Show app labels on hover.
    pub show_labels_on_hover: bool,
    /// Delay in milliseconds before auto-hiding.
    pub auto_hide_delay_ms: u32,
    /// Optionally hide Windows desktop icons for a minimal desk.
    pub hide_desktop_icons: bool,
    /// Reserve screen work area using `SHAppBarMessage`.
    pub reserve_appbar_space: bool,
    /// Context-aware material rules.
    pub materials: ContextualMaterials,
    /// Show tiling window manager workspaces (GlazeWM / Komorebi).
    pub show_twm_workspaces: bool,
    /// Optional GlazeWM IPC socket/endpoint override.
    pub glazewm_endpoint: Option<String>,
    /// Optional Komorebi IPC socket/endpoint override.
    pub komorebi_endpoint: Option<String>,
    /// Auto-hide when a window overlaps.
    pub auto_hide: bool,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: DockMode::GlassDock,
            position: crate::shell_config::DockPosition::Bottom,
            hide_stock_taskbar: false,
            icon_size: 48.0,
            magnification: 1.45,
            icon_gap_px: 8.0,
            padding_px: 10.0,
            corner_radius: 16.0,
            opacity: 0.88,
            show_running_dot: true,
            show_labels_on_hover: true,
            auto_hide_delay_ms: 400,
            hide_desktop_icons: false,
            reserve_appbar_space: true,
            materials: ContextualMaterials::default(),
            show_twm_workspaces: false,
            glazewm_endpoint: None,
            komorebi_endpoint: None,
            auto_hide: false,
        }
    }
}

/// Desktop widget engine configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetConfig {
    /// Enable desktop widgets canvas.
    pub enabled: bool,
    /// Enable magnetic snap-to-grid in Widget Studio.
    pub snap_to_grid: bool,
    /// Grid step in logical pixels.
    pub grid_size: f32,
    /// Show magnetic alignment guides while dragging widgets.
    pub show_alignment_guides: bool,
    /// Default corner radius applied to new widgets.
    pub default_corner_radius: f32,
    /// Default opacity applied to new widgets (`0.2..=1.0`).
    pub default_opacity: f32,
    /// Card border thickness in logical pixels.
    pub border_thickness: f32,
    /// Render subtle drop shadows beneath widgets.
    pub show_shadow: bool,
    /// Keep widgets pinned below normal windows (`Win+D` survival).
    pub survive_show_desktop: bool,
    /// Global click-through lock mode.
    pub lock_all: bool,
    /// Installed/active `.pgskin` identifiers.
    pub active_skins: Vec<String>,
    /// Sensor polling interval in milliseconds.
    pub poll_interval_ms: u64,
    /// Audio FFT capture rate in Hz.
    pub fft_fps: u32,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            snap_to_grid: true,
            grid_size: 16.0,
            show_alignment_guides: true,
            default_corner_radius: 12.0,
            default_opacity: 0.92,
            border_thickness: 1.0,
            show_shadow: true,
            survive_show_desktop: true,
            lock_all: false,
            active_skins: vec!["core.system-pulse".to_string()],
            poll_interval_ms: 1000,
            fft_fps: 60,
        }
    }
}

/// GPU adapter preference for hybrid laptops (keeps discrete GPU idle at 0% by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GpuPreference {
    /// Prefer integrated GPU to save battery and keep discrete GPUs idle on hybrid laptops.
    #[default]
    Integrated,
    /// Let the runtime pick any available hardware adapter.
    Auto,
    /// Prefer high-performance discrete GPU.
    Discrete,
}

/// Wallpaper scaling/alignment mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperFit {
    /// Scale proportionally to fill the monitor, cropping overflow.
    #[default]
    Fill,
    /// Scale proportionally to fit inside the monitor with letterboxing.
    Fit,
    /// Stretch non-uniformly to cover the monitor.
    Stretch,
    /// Keep native resolution centered.
    Center,
    /// Repeat seamlessly across the monitor.
    Tile,
}

/// Per-wallpaper color, orientation, and fit adjustments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperAdjustments {
    /// Brightness multiplier (`0.2..=2.0`, `1.0` = unchanged).
    pub brightness: f32,
    /// Contrast multiplier (`0.2..=2.0`, `1.0` = unchanged).
    pub contrast: f32,
    /// Saturation multiplier (`0.0..=2.5`, `1.0` = unchanged, `0.0` = monochrome).
    pub saturation: f32,
    /// Hue shift in degrees (`-180.0..=180.0`).
    pub hue_shift_deg: f32,
    /// Mirror wallpaper horizontally.
    pub flip_horizontal: bool,
    /// Mirror wallpaper vertically.
    pub flip_vertical: bool,
    /// Alignment / fit mode.
    pub fit: WallpaperFit,
}

impl Default for WallpaperAdjustments {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            hue_shift_deg: 0.0,
            flip_horizontal: false,
            flip_vertical: false,
            fit: WallpaperFit::Fill,
        }
    }
}

/// Timed wallpaper rotation playlist configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperPlaylist {
    /// Display name for the playlist.
    pub name: String,
    /// Ordered shader IDs or `.pgwall` paths.
    pub items: Vec<String>,
    /// Seconds between automatic wallpaper switches.
    pub interval_secs: u32,
    /// Shuffle rotation order deterministically.
    pub shuffle: bool,
    /// Enable automatic timed advancement.
    pub enabled: bool,
}

impl Default for WallpaperPlaylist {
    fn default() -> Self {
        Self {
            name: "Desk Rotation".to_string(),
            items: vec![
                "aurora-mesh".to_string(),
                "basalt-waves".to_string(),
                "liquid-glass".to_string(),
                "audio-horizon".to_string(),
                "monolith-stars".to_string(),
                "now-playing".to_string(),
            ],
            interval_secs: 300,
            shuffle: false,
            enabled: false,
        }
    }
}

/// Smart pause and power rules for Live Wallpaper (Lively parity+).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SmartPauseRules {
    /// Pause when any fullscreen app runs.
    pub pause_on_fullscreen: bool,
    /// Pause when a maximized window covers the monitor.
    pub pause_on_maximized: bool,
    /// Scope pause rules per-monitor instead of pausing all monitors.
    pub per_monitor_pause: bool,
    /// Pause on battery power.
    pub pause_on_battery: bool,
    /// Pause when Windows Battery Saver is enabled.
    pub pause_on_battery_saver: bool,
    /// Pause inside Remote Desktop (RDP) sessions.
    pub pause_on_rdp: bool,
    /// Pause wallpaper audio/animation when another application is actively playing audio.
    pub pause_on_other_audio: bool,
    /// Process names (case-insensitive) that force pause.
    pub excluded_processes: Vec<String>,
    /// Pause if GPU utilization exceeds this percentage (0 = disabled).
    pub gpu_usage_threshold_percent: u8,
}

impl Default for SmartPauseRules {
    fn default() -> Self {
        Self {
            pause_on_fullscreen: true,
            pause_on_maximized: false,
            per_monitor_pause: true,
            pause_on_battery: true,
            pause_on_battery_saver: true,
            pause_on_rdp: true,
            pause_on_other_audio: false,
            excluded_processes: vec![
                "blender.exe".to_string(),
                "adobe premiere pro.exe".to_string(),
            ],
            gpu_usage_threshold_percent: 85,
        }
    }
}

/// Live Wallpaper engine configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallpaperConfig {
    /// Enable live wallpaper worker.
    pub enabled: bool,
    /// Multi-monitor display mode.
    pub monitor_mode: MultiMonitorMode,
    /// Hybrid-laptop GPU adapter selection preference.
    pub gpu_preference: GpuPreference,
    /// Default wallpaper bundle ID or path.
    pub active_wallpaper: Option<String>,
    /// Per-monitor wallpaper overrides (monitor ID -> bundle ID/path).
    pub monitor_assignments: BTreeMap<String, String>,
    /// Target frame rate cap for wallpaper shaders/video.
    pub target_fps: u32,
    /// Playback speed multiplier (0.25 - 4.0).
    pub playback_speed: f32,
    /// Mute video wallpaper audio.
    pub mute_audio: bool,
    /// Audio volume (0.0 - 1.0).
    pub audio_volume: f32,
    /// Automatic GPU-to-CPU software fallback when GPU queues saturate.
    pub auto_software_fallback: bool,
    /// Adapt Control Hub accent color dynamically from the active Now Playing track.
    pub match_media_accent: bool,
    /// Per-wallpaper color, flip, and alignment adjustments.
    pub adjustments: WallpaperAdjustments,
    /// Timed playlist rotation settings.
    pub playlist: WallpaperPlaylist,
    /// Smart pause and power rules.
    pub smart_pause: SmartPauseRules,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            monitor_mode: MultiMonitorMode::Independent,
            gpu_preference: GpuPreference::Integrated,
            active_wallpaper: Some("core.aurora-mesh".to_string()),
            monitor_assignments: BTreeMap::new(),
            target_fps: 60,
            playback_speed: 1.0,
            mute_audio: true,
            audio_volume: 0.5,
            auto_software_fallback: true,
            match_media_accent: false,
            adjustments: WallpaperAdjustments::default(),
            playlist: WallpaperPlaylist::default(),
            smart_pause: SmartPauseRules::default(),
        }
    }
}

/// Two-tier safe lockscreen & ambient screensaver configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LockscreenConfig {
    /// Enable background WinRT dynamic lockscreen wallpaper updates.
    pub dynamic_wallpaper_enabled: bool,
    /// Update cadence in minutes.
    pub refresh_interval_minutes: u32,
    /// Bake weather badge into lockscreen image.
    pub bake_weather: bool,
    /// Bake calendar agenda into lockscreen image.
    pub bake_agenda: bool,
    /// Bake quote / custom message into lockscreen image.
    pub bake_quote: bool,
    /// Custom quote text.
    pub custom_quote: Option<String>,
    /// Idle timeout in minutes for `parget-saver.scr`.
    pub saver_idle_minutes: u32,
    /// Call `LockWorkStation()` when waking from screensaver.
    pub require_password_on_wake: bool,
    /// Show large GPU clock on ambient screensaver.
    pub saver_show_clock: bool,
    /// Show media controls on ambient screensaver.
    pub saver_show_media: bool,
}

impl Default for LockscreenConfig {
    fn default() -> Self {
        Self {
            dynamic_wallpaper_enabled: false,
            refresh_interval_minutes: 30,
            bake_weather: true,
            bake_agenda: true,
            bake_quote: false,
            custom_quote: None,
            saver_idle_minutes: 10,
            require_password_on_wake: false,
            saver_show_clock: true,
            saver_show_media: true,
        }
    }
}

/// Trigger conditions that automatically activate a profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ProfileTrigger {
    /// Activate when any of these process names is foreground.
    pub foreground_processes: Vec<String>,
    /// Activate when running on battery.
    pub on_battery: Option<bool>,
    /// Activate during time window `(start_hour, end_hour)` in 24h local time.
    pub hour_range: Option<(u8, u8)>,
}

/// Named desktop profile overriding key settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Profile slug identifier (e.g., `gaming`).
    pub id: String,
    /// Display name (e.g., `Gaming`).
    pub name: String,
    /// Short description.
    pub description: String,
    /// Theme override.
    pub theme: Option<ThemeConfig>,
    /// Island resting mode override.
    pub island_mode: Option<IslandMode>,
    /// Pause live wallpapers when this profile is active.
    pub pause_wallpapers: bool,
    /// Dock material override.
    pub dock_material: Option<SurfaceMaterial>,
    /// Reduce motion override.
    pub reduce_motion: bool,
    /// Automatic switching trigger.
    pub trigger: ProfileTrigger,
}

/// Root persistent configuration for Parget (`config.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PargetConfig {
    /// Schema version.
    pub schema_version: u32,
    /// Package identifier (`com.mayank.parget`).
    pub package_id: String,
    /// Preferred locale (`en-US`, `hi-IN`, `ar`, ...).
    pub locale: String,
    /// Simple vs Power UI mode.
    pub ui_mode: UiMode,
    /// Active profile ID.
    pub active_profile: String,
    /// Update channel (`stable` or `nightly`).
    pub update_channel: UpdateChannel,
    /// Enable optional Quick Command Palette (`Alt+Space`).
    pub command_palette_enabled: bool,
    /// Launch Parget automatically when the user signs in to Windows.
    pub start_on_login: bool,
    /// Community Registry repository (`mayank/parget-registry`).
    pub registry_repo: String,
    /// Accessibility settings.
    pub accessibility: AccessibilityConfig,
    /// Global theme tokens.
    pub theme: ThemeConfig,
    /// Live Island configuration.
    pub island: IslandConfig,
    /// Dock / Taskbar / Top Bar configuration.
    pub dock: DockConfig,
    /// Widget Engine configuration.
    pub widgets: WidgetConfig,
    /// Live Wallpaper configuration.
    pub wallpaper: WallpaperConfig,
    /// Lockscreen & Screensaver configuration.
    pub lockscreen: LockscreenConfig,
    /// Native keyboard-first Power Menu Flyout configuration.
    pub power_flyout: crate::shell_config::PowerFlyoutConfig,
    /// Transient system indicator flyouts configuration.
    pub indicator_flyouts: crate::shell_config::IndicatorFlyoutConfig,
    /// Optional custom Start Menu replacement configuration.
    pub start_menu: crate::shell_config::StartMenuConfig,
    /// Time-of-day procedural ambient scenes, depth clock, and palette sync.
    pub ambient_scenes: crate::shell_config::AmbientSceneConfig,
    /// Zero-injection window snapping / tiling configuration.
    pub window_tiling: crate::shell_config::WindowTilingConfig,
    /// Native system font management preferences.
    pub system_fonts: SystemFontsConfig,
    /// Enabled plugin IDs.
    pub enabled_plugins: Vec<String>,
    /// Configured profiles.
    pub profiles: Vec<Profile>,
}

/// Configuration for Parget's System Fonts manager.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemFontsConfig {
    /// Include regional East-Asian font stacks in preflight and planning.
    pub include_regional: bool,
    /// Scale donor vertical line metrics (`hhea` / `OS/2`) proportionally to match stock spacing.
    pub normalize_line_metrics: bool,
    /// Update `FontSubstitutes` so legacy dialogs and terminal fonts follow the active choice.
    pub update_substitutes: bool,
    /// Last selected primary regular `.ttf` file path.
    pub last_primary_path: Option<String>,
    /// Last selected monospace `.ttf` file path.
    pub last_mono_path: Option<String>,
    /// Last selected variable UI `.ttf` file path.
    pub last_variable_path: Option<String>,
    /// Optional custom GitHub repository (`owner/repo`) for browsing remote `.ttf` packs.
    pub catalog_repo: Option<String>,
}

impl Default for SystemFontsConfig {
    fn default() -> Self {
        Self {
            include_regional: true,
            normalize_line_metrics: true,
            update_substitutes: true,
            last_primary_path: None,
            last_mono_path: None,
            last_variable_path: None,
            catalog_repo: None,
        }
    }
}

impl Default for PargetConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            package_id: PACKAGE_ID.to_string(),
            locale: "en-US".to_string(),
            ui_mode: UiMode::Simple,
            active_profile: "work".to_string(),
            update_channel: UpdateChannel::Stable,
            command_palette_enabled: true,
            start_on_login: false,
            registry_repo: COMMUNITY_REGISTRY_REPO.to_string(),
            accessibility: AccessibilityConfig::default(),
            theme: ThemeConfig::default(),
            island: IslandConfig::default(),
            dock: DockConfig::default(),
            widgets: WidgetConfig::default(),
            wallpaper: WallpaperConfig::default(),
            lockscreen: LockscreenConfig::default(),
            power_flyout: crate::shell_config::PowerFlyoutConfig::default(),
            indicator_flyouts: crate::shell_config::IndicatorFlyoutConfig::default(),
            start_menu: crate::shell_config::StartMenuConfig::default(),
            ambient_scenes: crate::shell_config::AmbientSceneConfig::default(),
            window_tiling: crate::shell_config::WindowTilingConfig::default(),
            system_fonts: SystemFontsConfig::default(),
            enabled_plugins: Vec::new(),
            profiles: builtin_profiles(),
        }
    }
}

/// Built-in profiles matching the Parget blueprint.
#[must_use]
pub fn builtin_profiles() -> Vec<Profile> {
    vec![
        Profile {
            id: "work".to_string(),
            name: "Work".to_string(),
            description: "Balanced Acrylic dock, compact Island, full widget suite.".to_string(),
            theme: None,
            island_mode: Some(IslandMode::Compact),
            pause_wallpapers: false,
            dock_material: Some(SurfaceMaterial::Acrylic),
            reduce_motion: false,
            trigger: ProfileTrigger {
                hour_range: Some((9, 18)),
                ..ProfileTrigger::default()
            },
        },
        Profile {
            id: "gaming".to_string(),
            name: "Gaming".to_string(),
            description: "Pauses live wallpapers, thin-line Island, zero GPU overhead.".to_string(),
            theme: None,
            island_mode: Some(IslandMode::ThinLine),
            pause_wallpapers: true,
            dock_material: Some(SurfaceMaterial::Solid),
            reduce_motion: true,
            trigger: ProfileTrigger {
                foreground_processes: vec![
                    "cs2.exe".to_string(),
                    "valorant.exe".to_string(),
                    "cyberpunk2077.exe".to_string(),
                ],
                ..ProfileTrigger::default()
            },
        },
        Profile {
            id: "oled-night".to_string(),
            name: "OLED Night".to_string(),
            description: "Auto-hidden Island, true-black theme, burn-in safe.".to_string(),
            theme: Some(ThemeConfig {
                name: "OLED Midnight".to_string(),
                bg_hex: "#000000".to_string(),
                surface_hex: "#0A0C12".to_string(),
                accent_hex: "#38BDF8".to_string(),
                accent_secondary_hex: "#6366F1".to_string(),
                text_hex: "#CBD5E1".to_string(),
                material: SurfaceMaterial::Solid,
                ..ThemeConfig::default()
            }),
            island_mode: Some(IslandMode::Hidden),
            pause_wallpapers: false,
            dock_material: Some(SurfaceMaterial::Transparent),
            reduce_motion: false,
            trigger: ProfileTrigger {
                hour_range: Some((22, 6)),
                ..ProfileTrigger::default()
            },
        },
        Profile {
            id: "battery".to_string(),
            name: "Battery".to_string(),
            description: "Solid dock, paused wallpapers, reduced motion for max battery life."
                .to_string(),
            theme: None,
            island_mode: Some(IslandMode::Hidden),
            pause_wallpapers: true,
            dock_material: Some(SurfaceMaterial::Solid),
            reduce_motion: true,
            trigger: ProfileTrigger {
                on_battery: Some(true),
                ..ProfileTrigger::default()
            },
        },
    ]
}

impl PargetConfig {
    /// Returns the OS-appropriate config file path (`.../mayank/parget/config.toml`).
    #[must_use]
    pub fn default_config_path() -> PathBuf {
        ProjectDirs::from("com", "mayank", APP_NAME).map_or_else(
            || PathBuf::from("parget-config.toml"),
            |dirs| dirs.config_dir().join("config.toml"),
        )
    }

    /// Returns the OS-appropriate data directory path for installed `.pg*` packages.
    #[must_use]
    pub fn default_data_dir() -> PathBuf {
        ProjectDirs::from("com", "mayank", APP_NAME).map_or_else(
            || PathBuf::from("parget-data"),
            |dirs| dirs.data_dir().to_path_buf(),
        )
    }

    /// Loads config from disk, returning defaults if the file does not exist.
    pub fn load_from_path(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let cfg: Self = toml::from_str(&raw)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Persists config atomically to disk as pretty TOML.
    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(self)?;
        let tmp_path = path.with_extension("toml.tmp");
        fs::write(&tmp_path, serialized)?;
        fs::rename(tmp_path, path)?;
        Ok(())
    }

    /// Validates numeric ranges and invariants.
    pub fn validate(&self) -> Result<()> {
        if self.wallpaper.target_fps == 0 || self.wallpaper.target_fps > 360 {
            return Err(PargetError::InvalidConfig(
                "wallpaper.target_fps must be between 1 and 360".to_string(),
            ));
        }
        if !(0.1..=4.0).contains(&self.wallpaper.playback_speed) {
            return Err(PargetError::InvalidConfig(
                "wallpaper.playback_speed must be between 0.1 and 4.0".to_string(),
            ));
        }
        if !(0.0..=1.0).contains(&self.wallpaper.audio_volume) {
            return Err(PargetError::InvalidConfig(
                "wallpaper.audio_volume must be between 0.0 and 1.0".to_string(),
            ));
        }
        if !(0.8..=1.8).contains(&self.accessibility.text_scale) {
            return Err(PargetError::InvalidConfig(
                "accessibility.text_scale must be between 0.8 and 1.8".to_string(),
            ));
        }
        if self.dock.magnification < 1.0 || self.dock.magnification > 2.5 {
            return Err(PargetError::InvalidConfig(
                "dock.magnification must be between 1.0 and 2.5".to_string(),
            ));
        }
        if !(0.2..=1.0).contains(&self.dock.opacity) {
            return Err(PargetError::InvalidConfig(
                "dock.opacity must be between 0.2 and 1.0".to_string(),
            ));
        }
        if !(0.3..=1.0).contains(&self.island.opacity) {
            return Err(PargetError::InvalidConfig(
                "island.opacity must be between 0.3 and 1.0".to_string(),
            ));
        }
        if !(0.2..=2.0).contains(&self.wallpaper.adjustments.brightness)
            || !(0.2..=2.0).contains(&self.wallpaper.adjustments.contrast)
            || !(0.0..=2.5).contains(&self.wallpaper.adjustments.saturation)
        {
            return Err(PargetError::InvalidConfig(
                "wallpaper.adjustments brightness/contrast/saturation out of bounds".to_string(),
            ));
        }
        if !(0.75..=1.6).contains(&self.power_flyout.size_scale)
            || !(0.0..=1.0).contains(&self.power_flyout.transparency)
        {
            return Err(PargetError::InvalidConfig(
                "power_flyout size_scale (0.75..=1.6) or transparency (0.0..=1.0) out of bounds"
                    .to_string(),
            ));
        }
        if !(0.5..=10.0).contains(&self.indicator_flyouts.auto_dismiss_secs)
            || !(0.3..=1.0).contains(&self.indicator_flyouts.opacity)
        {
            return Err(PargetError::InvalidConfig(
                "indicator_flyouts auto_dismiss_secs or opacity out of bounds".to_string(),
            ));
        }
        if !(420.0..=1100.0).contains(&self.start_menu.width_px)
            || !(400.0..=860.0).contains(&self.start_menu.height_px)
            || !(3..=10).contains(&self.start_menu.grid_columns)
        {
            return Err(PargetError::InvalidConfig(
                "start_menu dimensions or grid_columns out of bounds".to_string(),
            ));
        }
        Ok(())
    }

    /// Applies a named profile to live config fields.
    pub fn apply_profile(&mut self, profile_id: &str) -> Result<Profile> {
        let profile = self
            .profiles
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(profile_id))
            .cloned()
            .ok_or_else(|| PargetError::NotFound(format!("profile '{profile_id}'")))?;

        self.active_profile = profile.id.clone();
        if let Some(theme) = &profile.theme {
            self.theme = theme.clone();
        }
        if let Some(island_mode) = profile.island_mode {
            self.island.mode = island_mode;
        }
        if let Some(mat) = profile.dock_material {
            self.dock.materials.desktop = mat;
        }
        self.accessibility.reduce_motion = profile.reduce_motion;
        Ok(profile)
    }

    /// Evaluates automatic profile triggers against current environment state.
    #[must_use]
    pub fn match_auto_profile(
        &self,
        foreground_process: Option<&str>,
        on_battery: bool,
        local_hour: u8,
    ) -> Option<&Profile> {
        // Priority: foreground app > battery > time range.
        if let Some(proc_name) = foreground_process {
            let lower = proc_name.to_ascii_lowercase();
            if let Some(p) = self.profiles.iter().find(|p| {
                p.trigger
                    .foreground_processes
                    .iter()
                    .any(|cand| cand.eq_ignore_ascii_case(&lower))
            }) {
                return Some(p);
            }
        }
        if on_battery
            && let Some(p) = self
                .profiles
                .iter()
                .find(|p| p.trigger.on_battery == Some(true))
        {
            return Some(p);
        }
        self.profiles.iter().find(|p| {
            if let Some((start, end)) = p.trigger.hour_range {
                if start <= end {
                    local_hour >= start && local_hour < end
                } else {
                    // Wraps midnight (e.g., 22..6)
                    local_hour >= start || local_hour < end
                }
            } else {
                false
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_toml() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("config.toml");
        let cfg = PargetConfig::default();
        cfg.save_to_path(&path).expect("save");
        let loaded = PargetConfig::load_from_path(&path).expect("load");
        assert_eq!(cfg, loaded);
        assert_eq!(loaded.package_id, "com.mayank.parget");
    }

    #[test]
    fn profile_auto_matching_prioritizes_process_then_battery_then_time() {
        let cfg = PargetConfig::default();
        assert_eq!(
            cfg.match_auto_profile(Some("CS2.exe"), true, 23)
                .map(|p| p.id.as_str()),
            Some("gaming")
        );
        assert_eq!(
            cfg.match_auto_profile(None, true, 12)
                .map(|p| p.id.as_str()),
            Some("battery")
        );
        assert_eq!(
            cfg.match_auto_profile(None, false, 23)
                .map(|p| p.id.as_str()),
            Some("oled-night")
        );
        assert_eq!(
            cfg.match_auto_profile(None, false, 14)
                .map(|p| p.id.as_str()),
            Some("work")
        );
    }

    #[test]
    fn apply_profile_updates_fields() {
        let mut cfg = PargetConfig::default();
        cfg.apply_profile("gaming").expect("gaming profile");
        assert_eq!(cfg.active_profile, "gaming");
        assert_eq!(cfg.island.mode, IslandMode::ThinLine);
        assert!(cfg.accessibility.reduce_motion);
    }
}
