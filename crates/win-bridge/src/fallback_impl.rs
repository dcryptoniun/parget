//! Safe cross-platform fallback backend for Linux/macOS development and CI tests.

use crate::types::{
    AppBarEdge, DesktopHostMode, ForegroundAppInfo, MonitorInfo, PowerStatus, Rect,
    WinBridgeResult, WorkerParentHandle,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

static SIM_TASKBAR_VISIBLE: AtomicBool = AtomicBool::new(true);

/// Returns a deterministic primary monitor layout on non-Windows hosts.
pub fn enumerate_monitors() -> WinBridgeResult<Vec<MonitorInfo>> {
    Ok(vec![MonitorInfo {
        id: "DISPLAY1".to_string(),
        name: "Primary Display (Simulated)".to_string(),
        primary: true,
        bounds: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
        work_area: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1032,
        },
        dpi_scale_percent: 100,
    }])
}

/// Returns AC-powered desktop status on non-Windows hosts.
pub fn query_power_status() -> WinBridgeResult<PowerStatus> {
    let on_battery = std::env::var("PARGET_SIM_BATTERY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    Ok(PowerStatus {
        on_battery,
        battery_saver: false,
        battery_percent: Some(if on_battery { 62 } else { 100 }),
        is_remote_session: std::env::var("SSH_CONNECTION").is_ok(),
    })
}

/// Returns `Ok(None)` when no Win32 foreground window is accessible.
pub fn query_foreground_app() -> WinBridgeResult<Option<ForegroundAppInfo>> {
    Ok(None)
}

/// Checks `PARGET_SAFE_MODE=1` on non-Windows hosts.
#[must_use]
pub fn is_safe_mode_requested() -> bool {
    std::env::var("PARGET_SAFE_MODE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Returns a simulated wallpaper worker parent handle.
pub fn attach_wallpaper_worker() -> WinBridgeResult<WorkerParentHandle> {
    Ok(WorkerParentHandle {
        mode: DesktopHostMode::Simulated,
        parent_hwnd: 0,
        explorer_restart_hook_active: false,
    })
}

/// Computes reserved work area rectangle without touching host WM state.
pub fn reserve_appbar(edge: AppBarEdge, thickness_px: i32) -> WinBridgeResult<Rect> {
    let t = thickness_px.max(0);
    let rect = match edge {
        AppBarEdge::Top => Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: t,
        },
        AppBarEdge::Bottom => Rect {
            x: 0,
            y: 1080 - t,
            width: 1920,
            height: t,
        },
        AppBarEdge::Left => Rect {
            x: 0,
            y: 0,
            width: t,
            height: 1080,
        },
        AppBarEdge::Right => Rect {
            x: 1920 - t,
            y: 0,
            width: t,
            height: 1080,
        },
    };
    Ok(rect)
}

/// Releases simulated AppBar reservation.
pub fn release_appbar() -> WinBridgeResult<()> {
    Ok(())
}

/// Updates simulated stock taskbar visibility state.
pub fn set_stock_taskbar_visible(visible: bool) -> WinBridgeResult<()> {
    SIM_TASKBAR_VISIBLE.store(visible, Ordering::SeqCst);
    tracing::debug!(visible, "simulated stock taskbar visibility updated");
    Ok(())
}

/// No-op workstation lock on non-Windows hosts.
pub fn lock_workstation() -> WinBridgeResult<()> {
    tracing::info!("lock_workstation called on non-Windows fallback backend");
    Ok(())
}

/// Validates lockscreen image path on non-Windows hosts.
pub fn set_native_lockscreen_image(_image_path: &Path) -> WinBridgeResult<bool> {
    Ok(false)
}

/// Returns empty Recycle Bin info on non-Windows hosts.
pub fn query_recycle_bin() -> WinBridgeResult<crate::types::RecycleBinInfo> {
    Ok(crate::types::RecycleBinInfo::default())
}

/// Records requested taskbar composition appearance without calling Win32.
pub fn apply_taskbar_appearance(
    appearance: crate::types::TaskbarAppearance,
) -> WinBridgeResult<()> {
    tracing::debug!(?appearance, "simulated taskbar composition accent applied");
    Ok(())
}

/// Returns `true` for registering simulated global hotkeys.
pub fn register_panic_hotkey() -> WinBridgeResult<bool> {
    Ok(false)
}

/// No-op DWM backdrop helper on non-Windows hosts.
pub fn apply_window_backdrop(
    _hwnd: isize,
    _backdrop: crate::types::WindowBackdrop,
    _dark_mode: bool,
) -> WinBridgeResult<()> {
    Ok(())
}

/// No-op Win+D Z-order pinning on non-Windows hosts.
pub fn pin_window_bottom(_hwnd: isize) -> WinBridgeResult<()> {
    Ok(())
}

/// Logs requested launch target on non-Windows hosts without executing arbitrary commands.
pub fn shell_open(target: &str) -> WinBridgeResult<()> {
    tracing::info!(target, "simulated shell_open launch");
    Ok(())
}

/// Returns `0` on non-Windows hosts where Explorer `TaskbarCreated` is absent.
pub fn taskbar_created_message_id() -> WinBridgeResult<u32> {
    Ok(0)
}

static SIM_LAUNCH_AT_LOGIN: AtomicBool = AtomicBool::new(false);

/// Simulates toggling `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Parget`.
pub fn set_launch_at_login(enabled: bool, exe_path: &str) -> WinBridgeResult<()> {
    SIM_LAUNCH_AT_LOGIN.store(enabled, Ordering::SeqCst);
    tracing::info!(enabled, exe_path, "simulated launch_at_login update");
    Ok(())
}

/// Returns simulated startup registration state on non-Windows hosts.
#[must_use]
pub fn is_launch_at_login_enabled() -> bool {
    SIM_LAUNCH_AT_LOGIN.load(Ordering::SeqCst)
}

static SIM_DESKTOP_ICONS_VISIBLE: AtomicBool = AtomicBool::new(true);

/// Simulates hiding or showing Windows desktop icons on non-Windows hosts.
pub fn set_desktop_icons_visible(visible: bool) -> WinBridgeResult<()> {
    SIM_DESKTOP_ICONS_VISIBLE.store(visible, Ordering::SeqCst);
    tracing::debug!(visible, "simulated desktop icons visibility updated");
    Ok(())
}

/// Returns simulated desktop icon visibility on non-Windows hosts.
#[must_use]
pub fn are_desktop_icons_visible() -> bool {
    SIM_DESKTOP_ICONS_VISIBLE.load(Ordering::SeqCst)
}

/// Returns neutral lock-key state on non-Windows hosts.
pub fn query_lock_keys() -> WinBridgeResult<crate::types::LockKeysState> {
    Ok(crate::types::LockKeysState::default())
}

/// Logs requested OS power action safely on non-Windows hosts without powering off the VM.
pub fn execute_power_action(action: crate::types::PowerActionKind) -> WinBridgeResult<()> {
    tracing::info!(?action, "simulated execute_power_action");
    Ok(())
}
