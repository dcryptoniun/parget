//! Isolated `unsafe` Win32/WinRT implementation for Windows 10/11 (including 24H2+).
//!
//! This is the ONLY module in the entire Parget workspace permitted to contain `unsafe`.

use crate::types::{
    AppBarEdge, DesktopHostMode, ForegroundAppInfo, MonitorInfo, PowerStatus, Rect, WinBridgeError,
    WinBridgeResult, WorkerParentHandle,
};
use std::path::Path;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
    SHAppBarMessage,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GWL_EXSTYLE, GetForegroundWindow, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextW, SM_REMOTESESSION, SMTO_NORMAL, SW_HIDE,
    SW_SHOW, SendMessageTimeoutW, ShowWindow, WS_EX_NOREDIRECTIONBITMAP,
};
use windows::core::{BOOL, PCWSTR, w};

const PROGMAN_SPAWN_WORKERW: u32 = 0x052C;

/// Enumerates connected monitors via `EnumDisplayMonitors`.
pub fn enumerate_monitors() -> WinBridgeResult<Vec<MonitorInfo>> {
    // SAFETY: callback only mutates the locally allocated Vec passed via LPARAM.
    let mut monitors: Vec<MonitorInfo> = Vec::new();
    let ptr = std::ptr::from_mut(&mut monitors) as isize;
    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        // SAFETY: `data` points to `Vec<MonitorInfo>` alive for the duration of EnumDisplayMonitors.
        let list = unsafe { &mut *(data.0 as *mut Vec<MonitorInfo>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(hmon, std::ptr::from_mut(&mut info.monitorInfo)) }.as_bool() {
            let name_len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let name = String::from_utf16_lossy(&info.szDevice[..name_len]);
            let rc = info.monitorInfo.rcMonitor;
            let wa = info.monitorInfo.rcWork;
            list.push(MonitorInfo {
                id: name.clone(),
                name,
                primary: (info.monitorInfo.dwFlags & 1) != 0,
                bounds: Rect {
                    x: rc.left,
                    y: rc.top,
                    width: rc.right - rc.left,
                    height: rc.bottom - rc.top,
                },
                work_area: Rect {
                    x: wa.left,
                    y: wa.top,
                    width: wa.right - wa.left,
                    height: wa.bottom - wa.top,
                },
                dpi_scale_percent: 100,
            });
        }
        BOOL(1)
    }
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(callback), LPARAM(ptr)) };
    if monitors.is_empty() {
        return Err(WinBridgeError::OsError(
            "EnumDisplayMonitors returned zero displays".to_string(),
        ));
    }
    Ok(monitors)
}

/// Reads battery, Battery Saver, and RDP session state.
pub fn query_power_status() -> WinBridgeResult<PowerStatus> {
    let mut sps = SYSTEM_POWER_STATUS::default();
    // SAFETY: valid mutable pointer to stack-allocated SYSTEM_POWER_STATUS.
    unsafe { GetSystemPowerStatus(&mut sps) }
        .map_err(|e| WinBridgeError::OsError(format!("GetSystemPowerStatus failed: {e}")))?;
    // SAFETY: GetSystemMetrics is thread-safe and reads OS metric constant.
    let is_remote = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
    let _ = ProcessIdToSessionId;
    Ok(PowerStatus {
        on_battery: sps.ACLineStatus == 0,
        battery_saver: sps.SystemStatusFlag == 1,
        battery_percent: (sps.BatteryLifePercent <= 100).then_some(sps.BatteryLifePercent),
        is_remote_session: is_remote,
    })
}

/// Queries the currently focused foreground window.
pub fn query_foreground_app() -> WinBridgeResult<Option<ForegroundAppInfo>> {
    // SAFETY: Win32 window queries on current foreground HWND.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return Ok(None);
    }
    let mut title_buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
    let title = String::from_utf16_lossy(&title_buf[..len.max(0) as usize]);
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    Ok(Some(ForegroundAppInfo {
        title,
        process_name: String::new(),
        bounds: Rect {
            x: rect.left,
            y: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        },
        is_maximized: false,
        is_fullscreen: false,
        is_start_menu: false,
        monitor_id: None,
    }))
}

/// Returns `true` if `VK_SHIFT` is held during startup.
#[must_use]
pub fn is_safe_mode_requested() -> bool {
    // SAFETY: GetAsyncKeyState has no preconditions.
    unsafe { (GetAsyncKeyState(i32::from(VK_SHIFT.0)) as u16 & 0x8000) != 0 }
}

/// Sends `0x052C` to `Progman` and detects Windows 11 24H2+ `WS_EX_NOREDIRECTIONBITMAP`.
pub fn attach_wallpaper_worker() -> WinBridgeResult<WorkerParentHandle> {
    // SAFETY: standard Progman / WorkerW discovery sequence without DLL injection.
    let progman = unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }
        .map_err(|e| WinBridgeError::OsError(format!("FindWindowW(Progman) failed: {e}")))?;

    let mut result = 0usize;
    let _ = unsafe {
        SendMessageTimeoutW(
            progman,
            PROGMAN_SPAWN_WORKERW,
            WPARAM(0x0D),
            LPARAM(1),
            SMTO_NORMAL,
            1000,
            Some(&mut result),
        )
    };

    let ex_style = unsafe { GetWindowLongPtrW(progman, GWL_EXSTYLE) } as u32;
    let is_24h2 = (ex_style & WS_EX_NOREDIRECTIONBITMAP.0) != 0;
    let mode = if is_24h2 {
        DesktopHostMode::Win11_24H2NoRedirection
    } else {
        DesktopHostMode::LegacyWorkerW
    };

    let parent = if is_24h2 {
        progman
    } else {
        unsafe { FindWindowExW(Some(progman), None, w!("WorkerW"), PCWSTR::null()) }
            .unwrap_or(progman)
    };

    Ok(WorkerParentHandle {
        mode,
        parent_hwnd: parent.0 as isize,
        explorer_restart_hook_active: false,
    })
}

/// Reserves screen work area using `SHAppBarMessage`.
pub fn reserve_appbar(edge: AppBarEdge, thickness_px: i32) -> WinBridgeResult<Rect> {
    let mut abd = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        uEdge: match edge {
            AppBarEdge::Top => ABE_TOP,
            AppBarEdge::Bottom => ABE_BOTTOM,
            AppBarEdge::Left => ABE_LEFT,
            AppBarEdge::Right => ABE_RIGHT,
        },
        rc: RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: thickness_px.max(0),
        },
        ..APPBARDATA::default()
    };
    // SAFETY: APPBARDATA has cbSize initialized accurately.
    unsafe {
        let _ = SHAppBarMessage(ABM_NEW, &mut abd);
        let _ = SHAppBarMessage(ABM_SETPOS, &mut abd);
    }
    Ok(Rect {
        x: abd.rc.left,
        y: abd.rc.top,
        width: abd.rc.right - abd.rc.left,
        height: abd.rc.bottom - abd.rc.top,
    })
}

/// Releases reserved AppBar space.
pub fn release_appbar() -> WinBridgeResult<()> {
    let mut abd = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        ..APPBARDATA::default()
    };
    // SAFETY: APPBARDATA has cbSize initialized.
    unsafe {
        let _ = SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
    Ok(())
}

/// Shows or hides `Shell_TrayWnd` and `Shell_SecondaryTrayWnd`.
pub fn set_stock_taskbar_visible(visible: bool) -> WinBridgeResult<()> {
    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    // SAFETY: FindWindowW/ShowWindow targeting stock Explorer tray classes.
    unsafe {
        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
            && !primary.0.is_null()
        {
            let _ = ShowWindow(primary, cmd);
        }
        let mut prev: Option<HWND> = None;
        while let Ok(sec) = FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), PCWSTR::null())
        {
            if sec.0.is_null() {
                break;
            }
            let _ = ShowWindow(sec, cmd);
            prev = Some(sec);
        }
    }
    Ok(())
}

/// Calls `LockWorkStation()`.
pub fn lock_workstation() -> WinBridgeResult<()> {
    // SAFETY: LockWorkStation takes no arguments.
    unsafe { LockWorkStation() }
        .map_err(|e| WinBridgeError::OsError(format!("LockWorkStation failed: {e}")))
}

/// Placeholder wrapper around WinRT `UserProfilePersonalizationSettings::TrySetLockScreenImageAsync`.
pub fn set_native_lockscreen_image(_image_path: &Path) -> WinBridgeResult<bool> {
    // Requires sparse MSIX package identity (`mayank.parget`) and WinRT feature activation.
    Ok(false)
}
