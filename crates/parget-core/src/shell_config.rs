//! Deeply customizable configuration schemas for Parget's Power Menu Flyout,
//! System Indicator Flyouts, and optional Custom Start Menu replacement.

use crate::config::SurfaceMaterial;
use serde::{Deserialize, Serialize};

/// Actions available inside the keyboard-first Power Menu Flyout and Start Menu power strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerAction {
    /// Lock the active session (`LockWorkStation`).
    Lock,
    /// Suspend system to RAM (sleep).
    Sleep,
    /// Suspend system to disk (hibernate).
    Hibernate,
    /// Reboot the machine.
    Restart,
    /// Power off the machine.
    Shutdown,
    /// Sign out the current user session.
    SignOut,
    /// Reboot into UEFI / BIOS firmware setup.
    RestartToUefi,
    /// Switch active Windows user account.
    SwitchUser,
}

impl PowerAction {
    /// Default ordered list of all supported power actions.
    pub const ALL: [Self; 8] = [
        Self::Lock,
        Self::Sleep,
        Self::Hibernate,
        Self::Restart,
        Self::Shutdown,
        Self::SignOut,
        Self::RestartToUefi,
        Self::SwitchUser,
    ];

    /// Human-readable button label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lock => "Lock",
            Self::Sleep => "Sleep",
            Self::Hibernate => "Hibernate",
            Self::Restart => "Restart",
            Self::Shutdown => "Shut down",
            Self::SignOut => "Sign out",
            Self::RestartToUefi => "UEFI / BIOS",
            Self::SwitchUser => "Switch user",
        }
    }

    /// Short compact glyph symbol for button rendering.
    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Lock => "🔒",
            Self::Sleep => "☾",
            Self::Hibernate => "❄",
            Self::Restart => "↻",
            Self::Shutdown => "⏻",
            Self::SignOut => "↪",
            Self::RestartToUefi => "⚙",
            Self::SwitchUser => "⇄",
        }
    }

    /// True if this action typically warrants an optional confirmation prompt.
    #[must_use]
    pub const fn is_destructive(self) -> bool {
        matches!(
            self,
            Self::Shutdown | Self::Restart | Self::SignOut | Self::RestartToUefi
        )
    }
}

/// Screen anchor position for the Power Menu Flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FlyoutPosition {
    /// Centered on the active display (ideal for keyboard navigation).
    #[default]
    Center,
    /// Top-center horizontal bar.
    Top,
    /// Bottom-center horizontal bar above the taskbar/dock.
    Bottom,
    /// Vertical rail anchored along the left screen edge.
    Left,
    /// Vertical rail anchored along the right screen edge.
    Right,
}

impl FlyoutPosition {
    /// Returns `true` when this anchor naturally arranges actions vertically.
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// Visual layout style for the Power Menu Flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FlyoutLayout {
    /// Sleek horizontal or vertical pill strip.
    #[default]
    CompactBar,
    /// Generous rounded cards with subtitles.
    Cards,
    /// Compact 2-row or 4-column button grid.
    Grid,
    /// Slim edge rail showing compact icons with optional labels.
    VerticalRail,
}

/// Theme preference shared by Flyouts and the custom Start Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FlyoutThemeMode {
    /// Follow Parget / OS theme automatically.
    #[default]
    System,
    /// Force dark glass surface.
    Dark,
    /// Force light glass surface.
    Light,
}

/// Complete configuration for Parget's native keyboard-first Power Menu Flyout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PowerFlyoutConfig {
    /// Enable the Power Menu Flyout.
    pub enabled: bool,
    /// Global trigger shortcut (e.g., `Alt+Q`, `Alt+P`, `Ctrl+Alt+Q`, `Win+C`).
    pub shortcut: String,
    /// Enable Windows 11 Copilot key / `Win+C` routing note (requires sparse package identity).
    pub copilot_key_enabled: bool,
    /// Screen placement anchor.
    pub position: FlyoutPosition,
    /// Card/strip/grid arrangement.
    pub layout: FlyoutLayout,
    /// Action pre-selected on open (pressing `Enter` triggers immediately).
    pub default_action: PowerAction,
    /// User-customized display order for actions.
    pub action_order: Vec<PowerAction>,
    /// Actions hidden from the flyout.
    pub hidden_actions: Vec<PowerAction>,
    /// Ask confirmation before shutting down.
    pub confirm_shutdown: bool,
    /// Ask confirmation before restarting (or entering UEFI).
    pub confirm_restart: bool,
    /// Ask confirmation before signing out.
    pub confirm_sign_out: bool,
    /// Ask confirmation before hibernating.
    pub confirm_hibernate: bool,
    /// Display text labels under/beside icons.
    pub show_labels: bool,
    /// Display keyboard navigation hints (`Arrows · Enter · Esc`).
    pub show_shortcuts_hint: bool,
    /// Highlight selected action with a crisp accent ring/indicator.
    pub show_accent_indicator: bool,
    /// Overall menu scale multiplier (`0.75..=1.6`).
    pub size_scale: f32,
    /// Distance from screen edge in logical pixels (`0.0..=120.0`).
    pub edge_margin_px: f32,
    /// Corner radius in logical pixels (`0.0..=28.0`).
    pub corner_radius: f32,
    /// Surface material.
    pub material: SurfaceMaterial,
    /// Toggle desktop backdrop blur independently from transparency.
    pub blur_enabled: bool,
    /// Surface transparency (`0.0` = solid opaque, `1.0` = maximum see-through).
    pub transparency: f32,
    /// Color scheme (`system`, `dark`, `light`).
    pub theme_mode: FlyoutThemeMode,
    /// Enable spring open/selection animations.
    pub animate: bool,
    /// Keep flyout surface warm in RAM (`true` = instant reopen, `false` = lower idle memory).
    pub keep_loaded: bool,
    /// Safe test mode that disables executing real OS power actions.
    pub preview_only: bool,
}

impl Default for PowerFlyoutConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            shortcut: "Alt+Q".to_string(),
            copilot_key_enabled: false,
            position: FlyoutPosition::Center,
            layout: FlyoutLayout::CompactBar,
            default_action: PowerAction::Sleep,
            action_order: vec![
                PowerAction::Lock,
                PowerAction::Sleep,
                PowerAction::Hibernate,
                PowerAction::Restart,
                PowerAction::Shutdown,
                PowerAction::SignOut,
            ],
            hidden_actions: vec![PowerAction::RestartToUefi, PowerAction::SwitchUser],
            confirm_shutdown: true,
            confirm_restart: true,
            confirm_sign_out: false,
            confirm_hibernate: false,
            show_labels: true,
            show_shortcuts_hint: true,
            show_accent_indicator: true,
            size_scale: 1.0,
            edge_margin_px: 24.0,
            corner_radius: 18.0,
            material: SurfaceMaterial::Acrylic,
            blur_enabled: true,
            transparency: 0.48,
            theme_mode: FlyoutThemeMode::System,
            animate: true,
            keep_loaded: false,
            preview_only: false,
        }
    }
}

/// Screen anchor for transient system indicator flyouts (Volume, Brightness, Lock Keys, Media).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum IndicatorPosition {
    /// Top-left corner.
    TopLeft,
    /// Top-center edge.
    #[default]
    TopCenter,
    /// Top-right corner.
    TopRight,
    /// Bottom-left corner.
    BottomLeft,
    /// Bottom-center above taskbar/dock.
    BottomCenter,
    /// Bottom-right near system tray.
    BottomRight,
}

/// Media-source app filtering mode for indicator & media flyouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppFilterMode {
    /// Show media sessions from all apps.
    #[default]
    All,
    /// Show only apps listed in `media_app_list`.
    Allowlist,
    /// Exclude apps listed in `media_app_list`.
    Blocklist,
}

/// Configuration for transient Volume, Brightness, Mic, Lock Keys, Network, and Media flyouts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IndicatorFlyoutConfig {
    /// Master enable switch for system indicator flyouts.
    pub enabled: bool,
    /// Screen anchor location.
    pub position: IndicatorPosition,
    /// Seconds before transient indicator auto-dismisses (`0.5..=10.0`).
    pub auto_dismiss_secs: f32,
    /// Suppress non-critical indicators while a fullscreen app or game is active.
    pub hide_in_fullscreen: bool,
    /// Show numeric percentage readout (`72%`).
    pub show_percentage: bool,
    /// Show active audio/display device name.
    pub show_device_name: bool,
    /// Show brief "Up Next" track banner when a song changes.
    pub show_up_next: bool,
    /// Show Volume flyout.
    pub enable_volume: bool,
    /// Show Brightness flyout.
    pub enable_brightness: bool,
    /// Show Caps Lock / Num Lock / Scroll Lock flyout.
    pub enable_lock_keys: bool,
    /// Show Media mini-card flyout (Play/Pause/Prev/Next/Shuffle/Repeat).
    pub enable_media: bool,
    /// Show Microphone mute flyout.
    pub enable_mic: bool,
    /// Show Wi-Fi / Bluetooth / Battery mode flyouts.
    pub enable_network: bool,
    /// Media session app filtering mode.
    pub media_app_filter_mode: AppFilterMode,
    /// Process/app names matched case-insensitively by `media_app_filter_mode`.
    pub media_app_list: Vec<String>,
    /// Scale multiplier (`0.75..=1.5`).
    pub scale: f32,
    /// Corner radius (`0.0..=28.0`).
    pub corner_radius: f32,
    /// Opacity (`0.3..=1.0`).
    pub opacity: f32,
    /// Surface material.
    pub material: SurfaceMaterial,
    /// Theme scheme.
    pub theme_mode: FlyoutThemeMode,
}

impl Default for IndicatorFlyoutConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            position: IndicatorPosition::TopCenter,
            auto_dismiss_secs: 2.2,
            hide_in_fullscreen: true,
            show_percentage: true,
            show_device_name: true,
            show_up_next: true,
            enable_volume: true,
            enable_brightness: true,
            enable_lock_keys: true,
            enable_media: true,
            enable_mic: true,
            enable_network: true,
            media_app_filter_mode: AppFilterMode::All,
            media_app_list: Vec::new(),
            scale: 1.0,
            corner_radius: 16.0,
            opacity: 0.92,
            material: SurfaceMaterial::Mica,
            theme_mode: FlyoutThemeMode::System,
        }
    }
}

/// Visual layout presets for Parget's optional custom Start Menu replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum StartMenuLayout {
    /// Clean pinned icon grid with optional recent strip and power footer.
    #[default]
    ModernGrid,
    /// Classic dual-pane layout: searchable apps/folders on left, pins & power rail on right.
    DualPaneClassic,
    /// Compact floating glass card focused on essentials.
    CompactGlass,
    /// Launcher-first command bar paired with fast tabbed file browser and color tags.
    LauncherFirst,
}

/// View mode for the All Apps section inside the custom Start Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppListViewMode {
    /// Multi-column icon grid.
    #[default]
    Grid,
    /// Compact alphabetical list.
    List,
    /// Grouped by category sections.
    Category,
}

/// Horizontal anchor for the custom Start Menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum StartMenuPosition {
    /// Docked near bottom-left corner.
    Left,
    /// Centered above dock/taskbar.
    #[default]
    Center,
    /// Docked near bottom-right corner.
    Right,
    /// Custom screen offset.
    Custom,
}

/// Standard user folders toggleable in the Start Menu quick-access rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuickFolderKind {
    /// User home folder.
    Home,
    /// Desktop folder.
    Desktop,
    /// Documents folder.
    Documents,
    /// Downloads folder.
    Downloads,
    /// Pictures folder.
    Pictures,
    /// Music folder.
    Music,
    /// Videos folder.
    Videos,
}

impl QuickFolderKind {
    /// All supported quick-access folder entries.
    pub const ALL: [Self; 7] = [
        Self::Home,
        Self::Desktop,
        Self::Documents,
        Self::Downloads,
        Self::Pictures,
        Self::Music,
        Self::Videos,
    ];

    /// Short display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Desktop => "Desktop",
            Self::Documents => "Documents",
            Self::Downloads => "Downloads",
            Self::Pictures => "Pictures",
            Self::Music => "Music",
            Self::Videos => "Videos",
        }
    }
}

/// User-renameable color tag used to organize pinned apps and quick files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColorTagDef {
    /// Stable slug ID.
    pub id: String,
    /// User-editable display label.
    pub name: String,
    /// Hex swatch color (`#RRGGBB`).
    pub color_hex: String,
}

/// Pinned app, folder, or shortcut inside the custom Start Menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartPinEntry {
    /// Unique identifier.
    pub id: String,
    /// Display name.
    pub label: String,
    /// Launch command, path, or URL.
    pub command: String,
    /// Category or folder group name.
    pub group: String,
    /// Optional accent hex color for tile badge.
    pub color_hex: String,
    /// Optional color tag ID.
    pub tag_id: Option<String>,
    /// True if target is a directory shortcut.
    pub is_folder: bool,
}

/// Full configuration for Parget's optional custom Start Menu replacement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartMenuConfig {
    /// Enable Parget's custom Start Menu module.
    pub enabled: bool,
    /// Optional opt-in Windows key intercept / replacement mode (always safe to disable).
    pub replace_win_key: bool,
    /// Toggle shortcut when not intercepting the Windows key.
    pub shortcut: String,
    /// Layout preset.
    pub layout: StartMenuLayout,
    /// All-apps view mode.
    pub app_view_mode: AppListViewMode,
    /// Screen anchor.
    pub position: StartMenuPosition,
    /// Custom menu width in logical pixels (`420..=1100`).
    pub width_px: f32,
    /// Custom menu height in logical pixels (`400..=860`).
    pub height_px: f32,
    /// Distance from screen edge in logical pixels (`0..=80`).
    pub edge_margin_px: f32,
    /// Number of columns in the pinned app grid (`3..=10`).
    pub grid_columns: u8,
    /// Icon tile size in logical pixels (`24..=64`).
    pub icon_size_px: f32,
    /// Show top search input connected to Parget's fuzzy palette.
    pub show_search_bar: bool,
    /// Show account/user header strip.
    pub show_user_profile: bool,
    /// Show recommended / recent items section.
    pub show_recommended: bool,
    /// Show quick-access folder rail (`Desktop`, `Downloads`, etc.).
    pub show_quick_folders: bool,
    /// Show power controls footer (`Lock`, `Sleep`, `Restart`, `Shut down`).
    pub show_power_controls: bool,
    /// Show user-renameable color tags filter bar.
    pub show_color_tags: bool,
    /// Show Quick Look preview pane in built-in file browser.
    pub show_file_preview_pane: bool,
    /// Enable dual-pane mode in the built-in quick file browser.
    pub dual_pane_files: bool,
    /// Show hidden dotfiles in quick file browser.
    pub show_hidden_files: bool,
    /// Surface material.
    pub material: SurfaceMaterial,
    /// Toggle blur separately from transparency.
    pub blur_enabled: bool,
    /// Background opacity (`0.3..=1.0`).
    pub opacity: f32,
    /// Corner radius (`0.0..=28.0`).
    pub corner_radius: f32,
    /// Render crisp subtle accent top/side bar.
    pub accent_bar: bool,
    /// Theme scheme.
    pub theme_mode: FlyoutThemeMode,
    /// User display name shown in header.
    pub user_display_name: String,
    /// Which quick-access folders appear in the rail.
    pub enabled_quick_folders: Vec<QuickFolderKind>,
    /// User-renameable color tags.
    pub color_tags: Vec<ColorTagDef>,
    /// Pinned apps, folders, and shortcuts.
    pub pins: Vec<StartPinEntry>,
}

impl Default for StartMenuConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            replace_win_key: false,
            shortcut: "Ctrl+Shift+Space".to_string(),
            layout: StartMenuLayout::ModernGrid,
            app_view_mode: AppListViewMode::Grid,
            position: StartMenuPosition::Center,
            width_px: 680.0,
            height_px: 560.0,
            edge_margin_px: 16.0,
            grid_columns: 6,
            icon_size_px: 40.0,
            show_search_bar: true,
            show_user_profile: true,
            show_recommended: true,
            show_quick_folders: true,
            show_power_controls: true,
            show_color_tags: true,
            show_file_preview_pane: true,
            dual_pane_files: false,
            show_hidden_files: false,
            material: SurfaceMaterial::Acrylic,
            blur_enabled: true,
            opacity: 0.90,
            corner_radius: 18.0,
            accent_bar: true,
            theme_mode: FlyoutThemeMode::System,
            user_display_name: "Mayank Meena".to_string(),
            enabled_quick_folders: vec![
                QuickFolderKind::Home,
                QuickFolderKind::Desktop,
                QuickFolderKind::Documents,
                QuickFolderKind::Downloads,
                QuickFolderKind::Pictures,
            ],
            color_tags: vec![
                ColorTagDef {
                    id: "work".to_string(),
                    name: "Work".to_string(),
                    color_hex: "#38BDF8".to_string(),
                },
                ColorTagDef {
                    id: "dev".to_string(),
                    name: "Dev".to_string(),
                    color_hex: "#818CF8".to_string(),
                },
                ColorTagDef {
                    id: "media".to_string(),
                    name: "Media".to_string(),
                    color_hex: "#F472B6".to_string(),
                },
                ColorTagDef {
                    id: "system".to_string(),
                    name: "System".to_string(),
                    color_hex: "#34D399".to_string(),
                },
                ColorTagDef {
                    id: "urgent".to_string(),
                    name: "Priority".to_string(),
                    color_hex: "#FBBF24".to_string(),
                },
            ],
            pins: vec![
                StartPinEntry {
                    id: "files".to_string(),
                    label: "Files".to_string(),
                    command: "explorer.exe".to_string(),
                    group: "Pinned".to_string(),
                    color_hex: "#38BDF8".to_string(),
                    tag_id: Some("work".to_string()),
                    is_folder: false,
                },
                StartPinEntry {
                    id: "terminal".to_string(),
                    label: "Terminal".to_string(),
                    command: "wt.exe".to_string(),
                    group: "Pinned".to_string(),
                    color_hex: "#818CF8".to_string(),
                    tag_id: Some("dev".to_string()),
                    is_folder: false,
                },
                StartPinEntry {
                    id: "editor".to_string(),
                    label: "Code".to_string(),
                    command: "code.exe".to_string(),
                    group: "Pinned".to_string(),
                    color_hex: "#60A5FA".to_string(),
                    tag_id: Some("dev".to_string()),
                    is_folder: false,
                },
                StartPinEntry {
                    id: "browser".to_string(),
                    label: "Browser".to_string(),
                    command: "msedge.exe".to_string(),
                    group: "Pinned".to_string(),
                    color_hex: "#34D399".to_string(),
                    tag_id: Some("work".to_string()),
                    is_folder: false,
                },
                StartPinEntry {
                    id: "music".to_string(),
                    label: "Music".to_string(),
                    command: "spotify.exe".to_string(),
                    group: "Pinned".to_string(),
                    color_hex: "#F472B6".to_string(),
                    tag_id: Some("media".to_string()),
                    is_folder: false,
                },
                StartPinEntry {
                    id: "settings".to_string(),
                    label: "Settings".to_string(),
                    command: "ms-settings:".to_string(),
                    group: "System".to_string(),
                    color_hex: "#94A3B8".to_string(),
                    tag_id: Some("system".to_string()),
                    is_folder: false,
                },
            ],
        }
    }
}

/// Screen anchor for the Live Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum IslandPosition {
    /// Centered along the top display edge.
    #[default]
    TopCenter,
    /// Top-left corner.
    TopLeft,
    /// Top-right corner.
    TopRight,
    /// Bottom-center above taskbar/dock.
    BottomCenter,
}

/// Screen edge anchor for the Glass Dock / Taskbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockPosition {
    /// Bottom edge (default).
    #[default]
    Bottom,
    /// Top edge.
    Top,
    /// Left vertical edge.
    Left,
    /// Right vertical edge.
    Right,
}

/// Visual style for the depth-occluded clock inside procedural ambient scenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SceneClockStyle {
    /// Minimal clean geometric numerals.
    #[default]
    Minimal,
    /// Tall editorial display numerals tucked behind foreground peaks and towers.
    EditorialTall,
    /// Subtle frosted pill suited to detailed photos.
    GlassPill,
}

/// Configuration for time-of-day procedural ambient scenes, depth clock, and palette sync.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AmbientSceneConfig {
    /// Currently selected procedural scene ID (e.g., `alpine-ridge`).
    pub active_scene: String,
    /// Automatically track local wall-clock time of day (repainting every 10 minutes).
    pub auto_time_of_day: bool,
    /// Manual preview/override hour (`0.0..=24.0`) used when scrubbing or `auto_time_of_day` is false.
    pub preview_hour: f32,
    /// Composite the desktop clock inside the scene wallpaper.
    pub clock_enabled: bool,
    /// Clock typography style.
    pub clock_style: SceneClockStyle,
    /// Tuck the clock behind scene foreground silhouettes (`occlusion_mask`).
    pub clock_depth_occlusion: bool,
    /// On arbitrary photos, automatically choose the calmest high-contrast spot.
    pub clock_auto_calm_spot: bool,
    /// Show subtle date hairline under the clock.
    pub clock_show_date: bool,
    /// Format time using 24-hour clock.
    pub clock_use_24h: bool,
    /// Clock blend opacity (`0.15..=1.0`).
    pub clock_opacity: f32,
    /// Automatically tint UI accent colors from the active scene or photo.
    pub auto_extract_palette: bool,
    /// Maximum cached PNG renders retained on disk (`4..=200`).
    pub cache_max_entries: usize,
    /// Saved original OS desktop wallpaper path for one-click safe restoration.
    pub original_wallpaper_backup: Option<String>,
}

impl Default for AmbientSceneConfig {
    fn default() -> Self {
        Self {
            active_scene: "alpine-ridge".to_string(),
            auto_time_of_day: true,
            preview_hour: 17.5,
            clock_enabled: true,
            clock_style: SceneClockStyle::EditorialTall,
            clock_depth_occlusion: true,
            clock_auto_calm_spot: true,
            clock_show_date: true,
            clock_use_24h: true,
            clock_opacity: 0.90,
            auto_extract_palette: true,
            cache_max_entries: 40,
            original_wallpaper_backup: None,
        }
    }
}

/// Configuration for zero-injection window snapping/tiling hotkeys and spacing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowTilingConfig {
    /// Enable window snapping hotkeys (`Ctrl+Alt+Arrows`, `Ctrl+Alt+Enter`, `Ctrl+Alt+C`).
    pub enabled: bool,
    /// Gap between adjacent snapped windows in pixels (`0..=48`).
    pub gap_px: i32,
    /// Margin from monitor work-area edges in pixels (`0..=64`).
    pub outer_margin_px: i32,
}

impl Default for WindowTilingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            gap_px: 8,
            outer_margin_px: 8,
        }
    }
}
