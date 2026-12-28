//! Isolated OS integration layer for **Parget**.
//!
//! All `unsafe` Win32/WinRT FFI lives strictly in this crate (`windows_impl`),
//! fulfilling `AGENTS.md` Rule #2. Non-Windows platforms and automated tests run
//! against the deterministic safe [`fallback_impl`] backend.

pub mod file_assoc;
pub mod guard;
pub mod types;

#[cfg(not(target_os = "windows"))]
pub mod fallback_impl;
#[cfg(target_os = "windows")]
pub mod windows_impl;

#[cfg(not(target_os = "windows"))]
use fallback_impl as platform;
#[cfg(target_os = "windows")]
use windows_impl as platform;

pub use file_assoc::{FileAssociationSpec, pg_file_associations};
pub use guard::{TaskbarGuard, install_panic_restore_hook, is_taskbar_hidden};
pub use types::{
    AppBarEdge, DesktopHostMode, ForegroundAppInfo, LockKeysState, MonitorInfo, PowerActionKind,
    PowerStatus, Rect, RecycleBinInfo, TaskbarAccentState, TaskbarAppearance, WinBridgeError,
    WinBridgeResult, WindowBackdrop, WindowSnapPosition, WindowSummary, WorkerParentHandle,
};

/// Enumerates connected displays and work areas.
pub fn enumerate_monitors() -> WinBridgeResult<Vec<MonitorInfo>> {
    platform::enumerate_monitors()
}

/// Queries system power, battery, saver, and RDP session status.
pub fn query_power_status() -> WinBridgeResult<PowerStatus> {
    platform::query_power_status()
}

/// Queries the currently focused foreground window.
pub fn query_foreground_app() -> WinBridgeResult<Option<ForegroundAppInfo>> {
    platform::query_foreground_app()
}

/// Returns `true` if `Shift` is held at launch (enters Parget Safe Mode).
#[must_use]
pub fn is_safe_mode_requested() -> bool {
    platform::is_safe_mode_requested()
}

/// Detects Windows 11 24H2+ `WS_EX_NOREDIRECTIONBITMAP` vs legacy `WorkerW` layout
/// and attaches a wallpaper surface window behind desktop icons.
pub fn attach_wallpaper_worker() -> WinBridgeResult<WorkerParentHandle> {
    platform::attach_wallpaper_worker()
}

/// Reserves desktop screen space (`SHAppBarMessage`) for Dock or Top Bar.
pub fn reserve_appbar(edge: AppBarEdge, thickness_px: i32) -> WinBridgeResult<Rect> {
    platform::reserve_appbar(edge, thickness_px)
}

/// Releases a previously reserved AppBar screen region.
pub fn release_appbar() -> WinBridgeResult<()> {
    platform::release_appbar()
}

/// Returns recommended `Win+D` survival placement metadata for widget hosts.
#[must_use]
pub const fn show_desktop_survival_flags() -> types::ShowDesktopFlags {
    types::ShowDesktopFlags {
        z_order_bottom: true,
        suppress_windowposchanging_raise: true,
        no_activate: true,
        tool_window: true,
    }
}

/// Hides the stock taskbar (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`) behind an RAII [`TaskbarGuard`].
pub fn hide_stock_taskbar_guarded() -> WinBridgeResult<TaskbarGuard> {
    platform::set_stock_taskbar_visible(false)?;
    Ok(TaskbarGuard::engage(restore_stock_taskbar_raw))
}

/// Unconditionally restores the stock Windows taskbar (`Shell_TrayWnd` / `Shell_SecondaryTrayWnd`).
pub fn restore_stock_taskbar_raw() -> WinBridgeResult<()> {
    platform::set_stock_taskbar_visible(true)
}

/// Applies TranslucentTB-style accent composition to the stock Windows taskbar.
pub fn apply_taskbar_appearance(appearance: TaskbarAppearance) -> WinBridgeResult<()> {
    platform::apply_taskbar_appearance(appearance)
}

/// Queries total Recycle Bin bytes and item count (`SHQueryRecycleBinW`).
pub fn query_recycle_bin() -> WinBridgeResult<RecycleBinInfo> {
    platform::query_recycle_bin()
}

/// Registers the global panic restore hotkey (`Ctrl+Alt+Shift+R`).
pub fn register_panic_hotkey() -> WinBridgeResult<bool> {
    platform::register_panic_hotkey()
}

/// Applies Windows 11 DWM backdrop material, dark title bar, and rounded corners.
pub fn apply_window_backdrop(
    hwnd: isize,
    backdrop: WindowBackdrop,
    dark_mode: bool,
) -> WinBridgeResult<()> {
    platform::apply_window_backdrop(hwnd, backdrop, dark_mode)
}

/// Pins a desktop widget window to `HWND_BOTTOM` without activating (`Win+D` survival).
pub fn pin_window_bottom(hwnd: isize) -> WinBridgeResult<()> {
    platform::pin_window_bottom(hwnd)
}

/// Locks the Windows workstation (used when waking from ambient screensaver if enabled).
pub fn lock_workstation() -> WinBridgeResult<()> {
    platform::lock_workstation()
}

/// Opens a desktop application, Windows URI (`ms-settings:`), or validated `http(s)` URL
/// via `ShellExecuteW` on Windows (no-op logger on non-Windows hosts).
pub fn shell_open(target: &str) -> WinBridgeResult<()> {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(WinBridgeError::InvalidInput(
            "shell_open target must be non-empty and free of control characters".to_string(),
        ));
    }
    platform::shell_open(trimmed)
}

/// Registers the Windows `"TaskbarCreated"` broadcast message used to detect `explorer.exe`
/// restarts and automatically re-anchor live wallpapers, widgets, and AppBars.
pub fn taskbar_created_message_id() -> WinBridgeResult<u32> {
    platform::taskbar_created_message_id()
}

/// Enables or disables starting Parget automatically when the user signs in to Windows
/// (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Parget`).
pub fn set_launch_at_login(enabled: bool, exe_path: &str) -> WinBridgeResult<()> {
    if enabled && (exe_path.trim().is_empty() || exe_path.chars().any(char::is_control)) {
        return Err(WinBridgeError::InvalidInput(
            "exe_path must be non-empty and free of control characters".to_string(),
        ));
    }
    platform::set_launch_at_login(enabled, exe_path.trim())
}

/// Returns whether Parget is currently registered to start on Windows sign-in.
#[must_use]
pub fn is_launch_at_login_enabled() -> bool {
    platform::is_launch_at_login_enabled()
}

/// Shows or hides desktop icons (`SysListView32` under `SHELLDLL_DefView`).
pub fn set_desktop_icons_visible(visible: bool) -> WinBridgeResult<()> {
    platform::set_desktop_icons_visible(visible)
}

/// Returns whether desktop icons are currently visible.
#[must_use]
pub fn are_desktop_icons_visible() -> bool {
    platform::are_desktop_icons_visible()
}

/// Queries live toggle states of Caps Lock, Num Lock, and Scroll Lock.
pub fn query_lock_keys() -> WinBridgeResult<LockKeysState> {
    platform::query_lock_keys()
}

/// Executes an OS power action (`Lock`, `Sleep`, `Hibernate`, `Restart`, `Shutdown`, `SignOut`, `RestartToUefi`, `SwitchUser`).
pub fn execute_power_action(action: PowerActionKind) -> WinBridgeResult<()> {
    platform::execute_power_action(action)
}

/// Snaps the active foreground window to a work-area half, quarter, center, or maximized region.
pub fn snap_foreground_window(
    pos: WindowSnapPosition,
    gap_px: i32,
    outer_margin_px: i32,
) -> WinBridgeResult<Rect> {
    platform::snap_foreground_window(pos, gap_px, outer_margin_px)
}

/// Lists visible top-level windows with titles for dock hover previews and window switching.
pub fn list_open_windows() -> WinBridgeResult<Vec<WindowSummary>> {
    platform::list_open_windows()
}

/// Restores (if minimized) and brings a top-level window handle to foreground focus.
pub fn focus_window(hwnd: isize) -> WinBridgeResult<()> {
    platform::focus_window(hwnd)
}

/// Politely requests closing a top-level window (`WM_CLOSE`).
pub fn close_window(hwnd: isize) -> WinBridgeResult<()> {
    platform::close_window(hwnd)
}

/// Reads the current OS desktop wallpaper image path (`SPI_GETDESKWALLPAPER`).
pub fn get_desktop_wallpaper_path() -> WinBridgeResult<String> {
    platform::get_desktop_wallpaper_path()
}

/// Sets the OS desktop wallpaper to a local image file (`SPI_SETDESKWALLPAPER`).
pub fn set_desktop_wallpaper_path(path: &str) -> WinBridgeResult<()> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(WinBridgeError::InvalidInput(
            "wallpaper path must be non-empty and free of control characters".to_string(),
        ));
    }
    platform::set_desktop_wallpaper_path(trimmed)
}

/// Updates the native Windows lockscreen wallpaper image via WinRT
/// (`UserProfilePersonalizationSettings::TrySetLockScreenImageAsync`).
///
/// On non-Windows hosts this validates the image path and returns `Ok(false)` cleanly.
pub fn set_native_lockscreen_image(image_path: &std::path::Path) -> WinBridgeResult<bool> {
    if !image_path.exists() {
        return Err(WinBridgeError::InvalidInput(format!(
            "lockscreen image does not exist: {}",
            image_path.display()
        )));
    }
    platform::set_native_lockscreen_image(image_path)
}

/// Returns `true` when running with elevated administrator privileges.
#[must_use]
pub fn is_elevated_admin() -> bool {
    platform::is_elevated_admin()
}

/// Returns `(major_version, build_number)` on Windows, or `(0, 0)` on non-Windows hosts.
#[must_use]
pub fn windows_version_info() -> (u32, u32) {
    platform::windows_version_info()
}

/// Reads named values from `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`.
pub fn read_system_font_registry(
    names: &[String],
) -> WinBridgeResult<Vec<(String, Option<String>)>> {
    platform::read_system_font_registry(names)
}

/// Writes or deletes named values under `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`.
pub fn write_system_font_registry(entries: &[(String, Option<String>)]) -> WinBridgeResult<()> {
    platform::write_system_font_registry(entries)
}

/// Reads named values from `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes`.
pub fn read_font_substitutes(names: &[String]) -> WinBridgeResult<Vec<(String, Option<String>)>> {
    platform::read_font_substitutes(names)
}

/// Writes or deletes named values under `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes`.
pub fn write_font_substitutes(entries: &[(String, Option<String>)]) -> WinBridgeResult<()> {
    platform::write_font_substitutes(entries)
}

/// Schedules a file replacement on the next Windows reboot (`MOVEFILE_DELAY_UNTIL_REBOOT`).
pub fn schedule_file_replace_on_reboot(
    source: &std::path::Path,
    destination: &std::path::Path,
) -> WinBridgeResult<()> {
    platform::schedule_file_replace_on_reboot(source, destination)
}

/// Checks whether `PendingFileRenameOperations` contains any of the specified lowercase markers.
pub fn has_pending_font_file_renames(markers: &[&str]) -> WinBridgeResult<bool> {
    platform::has_pending_font_file_renames(markers)
}

/// Broadcasts `WM_FONTCHANGE` to top-level windows with timeout safety.
pub fn broadcast_font_change() -> WinBridgeResult<bool> {
    platform::broadcast_font_change()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskbar_guard_restores_on_drop() {
        let _ = restore_stock_taskbar_raw();
        assert!(!is_taskbar_hidden());
        {
            let guard = hide_stock_taskbar_guarded().expect("hide guarded");
            assert!(is_taskbar_hidden());
            drop(guard);
        }
        assert!(!is_taskbar_hidden());
    }

    #[test]
    fn monitors_and_power_query_succeed() {
        let monitors = enumerate_monitors().expect("monitors");
        assert!(!monitors.is_empty());
        let power = query_power_status().expect("power");
        assert!(power.battery_percent.is_none_or(|p| p <= 100));
    }

    #[test]
    fn file_associations_use_mayank_parget() {
        let specs = pg_file_associations();
        assert_eq!(specs.len(), 5);
        for spec in specs {
            assert!(spec.prog_id.starts_with("mayank.parget."));
            assert!(spec.extension.starts_with(".pg"));
        }
    }

    #[test]
    fn window_snap_and_listing_work() {
        let left = snap_foreground_window(WindowSnapPosition::LeftHalf, 8, 12).expect("left");
        let right = snap_foreground_window(WindowSnapPosition::RightHalf, 8, 12).expect("right");
        assert_eq!(left.x, 12);
        assert!(right.x > left.x + left.width);
        let wins = list_open_windows().expect("windows");
        assert!(!wins.is_empty());
    }
}
