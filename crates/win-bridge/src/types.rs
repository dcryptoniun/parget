//! Shared OS bridge types independent of Win32 headers.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Convenience result alias for `win-bridge`.
pub type WinBridgeResult<T> = std::result::Result<T, WinBridgeError>;

/// Errors produced by OS bridge operations.
#[derive(Debug, Error)]
pub enum WinBridgeError {
    /// Underlying OS API call failed.
    #[error("OS API error: {0}")]
    OsError(String),
    /// Invalid caller input.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// Requested capability is unavailable on this OS build.
    #[error("unsupported on this platform: {0}")]
    Unsupported(String),
}

/// Screen rectangle in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    /// Left X coordinate.
    pub x: i32,
    /// Top Y coordinate.
    pub y: i32,
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
}

/// Connected display metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    /// Stable display identifier.
    pub id: String,
    /// Friendly monitor name.
    pub name: String,
    /// True for primary display.
    pub primary: bool,
    /// Full display bounds.
    pub bounds: Rect,
    /// Usable work area excluding taskbars/appbars.
    pub work_area: Rect,
    /// DPI scale factor percentage (e.g., 100, 125, 150, 200).
    pub dpi_scale_percent: u32,
}

/// Power and remote-session status used by smart pause rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerStatus {
    /// True if currently running on battery power.
    pub on_battery: bool,
    /// True if Windows Battery Saver mode is active.
    pub battery_saver: bool,
    /// Remaining battery charge percentage (0–100) if present.
    pub battery_percent: Option<u8>,
    /// True if running inside an RDP / remote desktop session.
    pub is_remote_session: bool,
}

/// Foreground window metadata for smart pause and profile auto-switching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForegroundAppInfo {
    /// Window title.
    pub title: String,
    /// Process executable name (e.g., `blender.exe`).
    pub process_name: String,
    /// Window bounds.
    pub bounds: Rect,
    /// True if the window is maximized.
    pub is_maximized: bool,
    /// True if the window covers an entire monitor (fullscreen).
    pub is_fullscreen: bool,
    /// True if Start Menu / Search overlay is currently focused.
    pub is_start_menu: bool,
    /// Monitor ID containing the window.
    pub monitor_id: Option<String>,
}

/// Screen edge for `SHAppBarMessage` space reservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppBarEdge {
    /// Top edge (Top Status Bar).
    Top,
    /// Bottom edge (Glass Dock / Modern Taskbar).
    Bottom,
    /// Left edge.
    Left,
    /// Right edge.
    Right,
}

/// Detected Windows desktop composition layout for wallpaper parenting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DesktopHostMode {
    /// Windows 11 24H2+ layout where `Progman` uses `WS_EX_NOREDIRECTIONBITMAP`.
    Win11_24H2NoRedirection,
    /// Legacy Windows 10 / pre-24H2 `WorkerW` sibling layout.
    LegacyWorkerW,
    /// Non-Windows simulation/native fallback host.
    Simulated,
}

/// Handle metadata returned after parenting a wallpaper worker behind desktop icons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkerParentHandle {
    /// Detected composition strategy.
    pub mode: DesktopHostMode,
    /// Native `HWND` value serialized as `isize` (0 on non-Windows).
    pub parent_hwnd: isize,
    /// Whether `explorer.exe` restart hook (`SetWinEventHook`) is active.
    pub explorer_restart_hook_active: bool,
}

/// Flags describing how desktop widget windows survive `Win+D` ("Show Desktop").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowDesktopFlags {
    /// Pin window Z-order to `HWND_BOTTOM`.
    pub z_order_bottom: bool,
    /// Intercept `WM_WINDOWPOSCHANGING` to prevent minimizing/raising.
    pub suppress_windowposchanging_raise: bool,
    /// Set `WS_EX_NOACTIVATE` so clicking widgets doesn't steal focus.
    pub no_activate: bool,
    /// Set `WS_EX_TOOLWINDOW` to hide from Alt+Tab.
    pub tool_window: bool,
}

/// Recycle Bin usage reported via `SHQueryRecycleBinW`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RecycleBinInfo {
    /// Total bytes occupied across all Recycle Bins.
    pub size_bytes: u64,
    /// Total item count in Recycle Bin.
    pub item_count: u64,
}

/// Accent composition policy applied to `Shell_TrayWnd` (TranslucentTB parity).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TaskbarAccentState {
    /// Stock Windows taskbar appearance.
    Normal,
    /// Fully transparent clear taskbar.
    Clear,
    /// Classic Gaussian blur behind taskbar.
    BlurBehind,
    /// Windows 10/11 Acrylic blur behind taskbar.
    #[default]
    AcrylicBlurBehind,
    /// Solid opaque colored taskbar.
    Opaque,
}

/// Accent state + tint color (`0xAARRGGBB`) pushed to Windows compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskbarAppearance {
    /// Composition accent state.
    pub state: TaskbarAccentState,
    /// Tint color in `0xAARRGGBB` (note: Windows `ACCENT_POLICY` uses `0xAABBGGRR` internally).
    pub tint_argb: u32,
}

/// Windows 11 DWM backdrop material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowBackdrop {
    /// Disabled backdrop.
    None,
    /// Mica wallpaper-tinted backdrop.
    Mica,
    /// Transient Acrylic blur backdrop.
    Acrylic,
    /// Mica Alt / Tabbed backdrop.
    Tabbed,
}

/// Hardware toggle states for Caps Lock, Num Lock, and Scroll Lock keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LockKeysState {
    /// True when Caps Lock is engaged.
    pub caps_lock: bool,
    /// True when Num Lock is engaged.
    pub num_lock: bool,
    /// True when Scroll Lock is engaged.
    pub scroll_lock: bool,
}

/// OS power action executed through `win-bridge`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerActionKind {
    /// Lock the current session.
    Lock,
    /// Suspend to RAM (sleep).
    Sleep,
    /// Suspend to disk (hibernate).
    Hibernate,
    /// Reboot the computer.
    Restart,
    /// Shut down the computer.
    Shutdown,
    /// Sign out the active user.
    SignOut,
    /// Reboot into UEFI / BIOS setup.
    RestartToUefi,
    /// Switch active user session.
    SwitchUser,
}

/// Window tiling / snap destination relative to the active monitor work area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowSnapPosition {
    /// Left 50% of the monitor work area.
    LeftHalf,
    /// Right 50% of the monitor work area.
    RightHalf,
    /// Top 50% of the monitor work area.
    TopHalf,
    /// Bottom 50% of the monitor work area.
    BottomHalf,
    /// Top-left quadrant.
    TopLeftQuarter,
    /// Top-right quadrant.
    TopRightQuarter,
    /// Bottom-left quadrant.
    BottomLeftQuarter,
    /// Bottom-right quadrant.
    BottomRightQuarter,
    /// Fill the entire work area (respecting optional gaps/margins).
    Maximize,
    /// Center at a comfortable 72% × 78% footprint.
    Center,
    /// Restore window to normal floating state.
    Restore,
}

/// Metadata summary of a top-level desktop window for dock previews and switcher lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSummary {
    /// Raw window handle value (`HWND as isize`).
    pub hwnd: isize,
    /// Visible window title text.
    pub title: String,
    /// Win32 window class name.
    pub class_name: String,
    /// Owning process ID.
    pub process_id: u32,
    /// True if currently minimized.
    pub minimized: bool,
    /// True if currently maximized.
    pub maximized: bool,
}
