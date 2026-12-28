//! Isolated `unsafe` Win32/WinRT implementation for Windows 10/11 (including 24H2+).
//!
//! This is the ONLY module in the entire Parget workspace permitted to contain `unsafe`.

use crate::types::{
    AppBarEdge, DesktopHostMode, ForegroundAppInfo, MonitorInfo, PowerStatus, Rect, RecycleBinInfo,
    TaskbarAccentState, TaskbarAppearance, WinBridgeError, WinBridgeResult, WindowBackdrop,
    WorkerParentHandle,
};
use std::path::Path;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MONITORINFOEXW, MonitorFromWindow,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_SHIFT, RegisterHotKey, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_NEW, ABM_REMOVE, ABM_SETPOS, APPBARDATA,
    SHAppBarMessage, SHQUERYRBINFO, SHQueryRecycleBinW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    HWND_BOTTOM, SM_REMOTESESSION, SMTO_NORMAL, SW_HIDE, SW_SHOW, SW_SHOWMAXIMIZED, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW, SetWindowPos, ShowWindow, WINDOWPLACEMENT,
    WS_EX_NOREDIRECTIONBITMAP,
};
use windows::core::{BOOL, PCWSTR, PWSTR, s, w};

const PROGMAN_SPAWN_WORKERW: u32 = 0x052C;
const PANIC_HOTKEY_ID: i32 = 0x5041; // 'PA'
const WCA_ACCENT_POLICY: i32 = 19;

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: i32,
    pv_data: *mut AccentPolicy,
    cb_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

/// Enumerates connected monitors via `EnumDisplayMonitors`.
pub fn enumerate_monitors() -> WinBridgeResult<Vec<MonitorInfo>> {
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
    Ok(PowerStatus {
        on_battery: sps.ACLineStatus == 0,
        battery_saver: sps.SystemStatusFlag == 1,
        battery_percent: (sps.BatteryLifePercent <= 100).then_some(sps.BatteryLifePercent),
        is_remote_session: is_remote,
    })
}

/// Queries the currently focused foreground window including process name, maximized,
/// fullscreen, and Start Menu / Search detection.
pub fn query_foreground_app() -> WinBridgeResult<Option<ForegroundAppInfo>> {
    // SAFETY: Win32 queries on active foreground HWND.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return Ok(None);
    }

    let mut title_buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
    let title = String::from_utf16_lossy(&title_buf[..len.max(0) as usize]);

    let mut class_buf = [0u16; 128];
    let class_len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
    let class_name = String::from_utf16_lossy(&class_buf[..class_len.max(0) as usize]);

    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(hwnd, &mut rect) };

    let mut placement = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..WINDOWPLACEMENT::default()
    };
    let is_maximized = unsafe { GetWindowPlacement(hwnd, &mut placement) }.is_ok()
        && placement.showCmd == SW_SHOWMAXIMIZED.0 as u32;

    let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut mon_info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    let is_fullscreen = unsafe { GetMonitorInfoW(hmon, &mut mon_info) }.as_bool()
        && rect.left <= mon_info.rcMonitor.left
        && rect.top <= mon_info.rcMonitor.top
        && rect.right >= mon_info.rcMonitor.right
        && rect.bottom >= mon_info.rcMonitor.bottom;

    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let process_name = if pid != 0 {
        query_process_name(pid).unwrap_or_default()
    } else {
        String::new()
    };

    let is_start_menu = class_name == "Windows.UI.Core.CoreWindow"
        && (title.eq_ignore_ascii_case("Start") || title.eq_ignore_ascii_case("Search"))
        || process_name.eq_ignore_ascii_case("StartMenuExperienceHost.exe")
        || process_name.eq_ignore_ascii_case("SearchHost.exe");

    Ok(Some(ForegroundAppInfo {
        title,
        process_name,
        bounds: Rect {
            x: rect.left,
            y: rect.top,
            width: rect.right - rect.left,
            height: rect.bottom - rect.top,
        },
        is_maximized,
        is_fullscreen,
        is_start_menu,
        monitor_id: None,
    }))
}

fn query_process_name(pid: u32) -> Option<String> {
    // SAFETY: opens process with limited query rights and always closes handle.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 512];
    let mut size = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    }
    .is_ok();
    let _ = unsafe { CloseHandle(handle) };
    if !ok {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..size as usize]);
    full.rsplit(['\\', '/']).next().map(str::to_string)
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

/// Applies TranslucentTB-style composition accent policy to `Shell_TrayWnd`
/// and all `Shell_SecondaryTrayWnd` bars via `SetWindowCompositionAttribute`.
pub fn apply_taskbar_appearance(appearance: TaskbarAppearance) -> WinBridgeResult<()> {
    // Convert 0xAARRGGBB -> Windows 0xAABBGGRR.
    let a = (appearance.tint_argb >> 24) & 0xFF;
    let r = (appearance.tint_argb >> 16) & 0xFF;
    let g = (appearance.tint_argb >> 8) & 0xFF;
    let b = appearance.tint_argb & 0xFF;
    let abgr = (a << 24) | (b << 16) | (g << 8) | r;

    let accent_state = match appearance.state {
        TaskbarAccentState::Normal => 0,
        TaskbarAccentState::Clear => 2,
        TaskbarAccentState::BlurBehind => 3,
        TaskbarAccentState::AcrylicBlurBehind => 4,
        TaskbarAccentState::Opaque => 1,
    };

    // SAFETY: resolves user32!SetWindowCompositionAttribute dynamically and calls it on tray HWNDs.
    unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).map_err(|e| {
            WinBridgeError::OsError(format!("GetModuleHandleW(user32) failed: {e}"))
        })?;
        let proc =
            GetProcAddress(user32, s!("SetWindowCompositionAttribute")).ok_or_else(|| {
                WinBridgeError::Unsupported("SetWindowCompositionAttribute unavailable".to_string())
            })?;
        let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc);

        let mut policy = AccentPolicy {
            accent_state,
            accent_flags: 2,
            gradient_color: abgr,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: WCA_ACCENT_POLICY,
            pv_data: &mut policy,
            cb_data: std::mem::size_of::<AccentPolicy>(),
        };

        if let Ok(primary) = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
            && !primary.0.is_null()
        {
            let _ = func(primary, &mut data);
        }
        let mut prev: Option<HWND> = None;
        while let Ok(sec) = FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), PCWSTR::null())
        {
            if sec.0.is_null() {
                break;
            }
            let _ = func(sec, &mut data);
            prev = Some(sec);
        }
    }
    Ok(())
}

/// Queries total Recycle Bin bytes and item count (`SHQueryRecycleBinW`).
pub fn query_recycle_bin() -> WinBridgeResult<RecycleBinInfo> {
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..SHQUERYRBINFO::default()
    };
    // SAFETY: SHQUERYRBINFO has cbSize set accurately.
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }
        .map_err(|e| WinBridgeError::OsError(format!("SHQueryRecycleBinW failed: {e}")))?;
    Ok(RecycleBinInfo {
        size_bytes: info.i64Size.max(0) as u64,
        item_count: info.i64NumItems.max(0) as u64,
    })
}

/// Registers the global panic restore hotkey (`Ctrl+Alt+Shift+R`).
pub fn register_panic_hotkey() -> WinBridgeResult<bool> {
    let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_ALT | MOD_SHIFT;
    // SAFETY: registers thread hotkey 'R' (0x52).
    let res = unsafe { RegisterHotKey(None, PANIC_HOTKEY_ID, mods, 0x52) };
    Ok(res.is_ok())
}

/// Applies Windows 11 DWM backdrop material, dark title bar, and rounded corners.
pub fn apply_window_backdrop(
    hwnd_val: isize,
    backdrop: WindowBackdrop,
    dark_mode: bool,
) -> WinBridgeResult<()> {
    let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
    let dark: i32 = i32::from(dark_mode);
    let corner: i32 = DWMWCP_ROUND.0;
    let backdrop_type: DWM_SYSTEMBACKDROP_TYPE = DWM_SYSTEMBACKDROP_TYPE(match backdrop {
        WindowBackdrop::None => 1,
        WindowBackdrop::Mica => 2,
        WindowBackdrop::Acrylic => 3,
        WindowBackdrop::Tabbed => 4,
    });
    // SAFETY: valid DWM attributes with matching sizes.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            std::ptr::from_ref(&dark).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&corner).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            std::ptr::from_ref(&backdrop_type).cast(),
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
    }
    Ok(())
}

/// Pins a desktop widget host window to `HWND_BOTTOM` without activating (`Win+D` survival).
pub fn pin_window_bottom(hwnd_val: isize) -> WinBridgeResult<()> {
    let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
    // SAFETY: repositions existing HWND to bottom Z-order only.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .map_err(|e| WinBridgeError::OsError(format!("SetWindowPos(HWND_BOTTOM) failed: {e}")))
}

/// Calls `LockWorkStation()`.
pub fn lock_workstation() -> WinBridgeResult<()> {
    // SAFETY: LockWorkStation takes no arguments.
    unsafe { LockWorkStation() }
        .map_err(|e| WinBridgeError::OsError(format!("LockWorkStation failed: {e}")))
}

/// Wrapper around WinRT `UserProfilePersonalizationSettings::TrySetLockScreenImageAsync`.
pub fn set_native_lockscreen_image(_image_path: &Path) -> WinBridgeResult<bool> {
    // Requires sparse MSIX package identity (`mayank.parget`) registered on Windows 11.
    Ok(false)
}

/// Launches an app, Windows URI (`ms-settings:`), or URL via `ShellExecuteW`.
pub fn shell_open(target: &str) -> WinBridgeResult<()> {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let mut wide: Vec<u16> = target.encode_utf16().collect();
    wide.push(0);
    // SAFETY: NUL-terminated UTF-16 string passed to ShellExecuteW with "open" verb.
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(WinBridgeError::OsError(format!(
            "ShellExecuteW failed with code {}",
            res.0 as isize
        )));
    }
    Ok(())
}

/// Registers the `"TaskbarCreated"` window message broadcast whenever `explorer.exe` restarts.
pub fn taskbar_created_message_id() -> WinBridgeResult<u32> {
    use windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW;
    // SAFETY: static wide string literal passed to RegisterWindowMessageW.
    let msg = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if msg == 0 {
        return Err(WinBridgeError::OsError(
            "RegisterWindowMessageW(TaskbarCreated) returned 0".to_string(),
        ));
    }
    Ok(msg)
}

/// Registers or removes Parget in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn set_launch_at_login(enabled: bool, exe_path: &str) -> WinBridgeResult<()> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegDeleteValueW, RegSetValueExW,
    };

    let mut key = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            PCWSTR::null(),
            windows::Win32::System::Registry::REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status.is_err() {
        return Err(WinBridgeError::OsError(format!(
            "RegCreateKeyExW(Run) failed: {status:?}"
        )));
    }

    let result = if enabled {
        let value = format!("\"{exe_path}\" --minimized");
        let mut wide: Vec<u16> = value.encode_utf16().collect();
        wide.push(0);
        let bytes =
            unsafe { std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2) };
        let st = unsafe { RegSetValueExW(key, w!("Parget"), Some(0), REG_SZ, Some(bytes)) };
        if st.is_err() {
            Err(WinBridgeError::OsError(format!(
                "RegSetValueExW(Parget) failed: {st:?}"
            )))
        } else {
            Ok(())
        }
    } else {
        // Deleting a non-existent value is treated as success.
        let _ = unsafe { RegDeleteValueW(key, w!("Parget")) };
        Ok(())
    };
    let _ = unsafe { RegCloseKey(key) };
    result
}

/// Checks whether `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Parget` exists.
#[must_use]
pub fn is_launch_at_login_enabled() -> bool {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };
    let mut key = HKEY::default();
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            Some(0),
            KEY_QUERY_VALUE,
            &mut key,
        )
    };
    if opened.is_err() {
        return false;
    }
    let mut size = 0u32;
    let exists =
        unsafe { RegQueryValueExW(key, w!("Parget"), None, None, None, Some(&mut size)) }.is_ok();
    let _ = unsafe { RegCloseKey(key) };
    exists
}

fn find_desktop_listview() -> Option<HWND> {
    // SAFETY: read-only traversal of Progman / WorkerW -> SHELLDLL_DefView -> SysListView32.
    unsafe {
        if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null())
            && let Ok(def_view) =
                FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null())
            && !def_view.0.is_null()
            && let Ok(list) =
                FindWindowExW(Some(def_view), None, w!("SysListView32"), PCWSTR::null())
            && !list.0.is_null()
        {
            return Some(list);
        }
        let mut worker: Option<HWND> = None;
        while let Ok(w) = FindWindowExW(None, worker, w!("WorkerW"), PCWSTR::null()) {
            if w.0.is_null() {
                break;
            }
            if let Ok(def_view) =
                FindWindowExW(Some(w), None, w!("SHELLDLL_DefView"), PCWSTR::null())
                && !def_view.0.is_null()
                && let Ok(list) =
                    FindWindowExW(Some(def_view), None, w!("SysListView32"), PCWSTR::null())
                && !list.0.is_null()
            {
                return Some(list);
            }
            worker = Some(w);
        }
    }
    None
}

/// Shows or hides desktop icons (`SysListView32` under `SHELLDLL_DefView`).
pub fn set_desktop_icons_visible(visible: bool) -> WinBridgeResult<()> {
    let hwnd = find_desktop_listview().ok_or_else(|| {
        WinBridgeError::OsError("Could not locate desktop icon list window".to_string())
    })?;
    let cmd = if visible { SW_SHOW } else { SW_HIDE };
    // SAFETY: toggles visibility of Explorer's icon list window only.
    unsafe {
        let _ = ShowWindow(hwnd, cmd);
    }
    Ok(())
}

/// Returns whether desktop icons are currently visible.
#[must_use]
pub fn are_desktop_icons_visible() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    find_desktop_listview().is_none_or(|hwnd| unsafe { IsWindowVisible(hwnd) }.as_bool())
}

/// Queries live toggle states of Caps Lock, Num Lock, and Scroll Lock via `GetKeyState`.
pub fn query_lock_keys() -> WinBridgeResult<crate::types::LockKeysState> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL,
    };
    // SAFETY: GetKeyState has no preconditions; low bit indicates toggle state.
    unsafe {
        Ok(crate::types::LockKeysState {
            caps_lock: (GetKeyState(i32::from(VK_CAPITAL.0)) & 0x0001) != 0,
            num_lock: (GetKeyState(i32::from(VK_NUMLOCK.0)) & 0x0001) != 0,
            scroll_lock: (GetKeyState(i32::from(VK_SCROLL.0)) & 0x0001) != 0,
        })
    }
}

fn enable_shutdown_privilege() -> WinBridgeResult<()> {
    use windows::Win32::Foundation::LUID;
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
        SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    // SAFETY: standard OpenProcessToken -> LookupPrivilegeValueW -> AdjustTokenPrivileges flow.
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|e| WinBridgeError::OsError(format!("OpenProcessToken failed: {e}")))?;

        let mut luid = LUID::default();
        let lookup = LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid);
        if lookup.is_ok() {
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES {
                    Luid: luid,
                    Attributes: SE_PRIVILEGE_ENABLED,
                }],
            };
            let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(token);
        lookup.map_err(|e| WinBridgeError::OsError(format!("LookupPrivilegeValueW failed: {e}")))
    }
}

/// Executes an OS power action using documented Win32 APIs.
pub fn execute_power_action(action: crate::types::PowerActionKind) -> WinBridgeResult<()> {
    use crate::types::PowerActionKind;
    use windows::Win32::System::Power::SetSuspendState;
    use windows::Win32::System::Shutdown::{
        EWX_LOGOFF, EWX_REBOOT, EWX_SHUTDOWN, ExitWindowsEx, SHTDN_REASON_MAJOR_OTHER,
    };

    match action {
        PowerActionKind::Lock | PowerActionKind::SwitchUser => lock_workstation(),
        PowerActionKind::Sleep => {
            // SAFETY: suspends system to RAM without forcing unresponsive apps.
            if unsafe { SetSuspendState(false, false, false) } {
                Ok(())
            } else {
                Err(WinBridgeError::OsError(
                    "SetSuspendState(sleep) failed".to_string(),
                ))
            }
        }
        PowerActionKind::Hibernate => {
            // SAFETY: suspends system to hibernation file.
            if unsafe { SetSuspendState(true, false, false) } {
                Ok(())
            } else {
                Err(WinBridgeError::OsError(
                    "SetSuspendState(hibernate) failed".to_string(),
                ))
            }
        }
        PowerActionKind::SignOut => {
            // SAFETY: signs out active user session.
            unsafe { ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_MAJOR_OTHER) }
                .map_err(|e| WinBridgeError::OsError(format!("ExitWindowsEx(LOGOFF) failed: {e}")))
        }
        PowerActionKind::Restart => {
            enable_shutdown_privilege()?;
            // SAFETY: reboots workstation after acquiring SeShutdownPrivilege.
            unsafe { ExitWindowsEx(EWX_REBOOT, SHTDN_REASON_MAJOR_OTHER) }
                .map_err(|e| WinBridgeError::OsError(format!("ExitWindowsEx(REBOOT) failed: {e}")))
        }
        PowerActionKind::Shutdown => {
            enable_shutdown_privilege()?;
            // SAFETY: shuts down workstation after acquiring SeShutdownPrivilege.
            unsafe { ExitWindowsEx(EWX_SHUTDOWN, SHTDN_REASON_MAJOR_OTHER) }.map_err(|e| {
                WinBridgeError::OsError(format!("ExitWindowsEx(SHUTDOWN) failed: {e}"))
            })
        }
        PowerActionKind::RestartToUefi => {
            let status = std::process::Command::new("shutdown.exe")
                .args(["/r", "/fw", "/t", "0"])
                .status()
                .map_err(|e| WinBridgeError::OsError(format!("shutdown /r /fw failed: {e}")))?;
            if status.success() {
                Ok(())
            } else {
                Err(WinBridgeError::OsError(
                    "Firmware reboot requires elevation or UEFI support".to_string(),
                ))
            }
        }
    }
}

/// Computes target snapped rectangle inside a monitor work area.
#[must_use]
pub fn compute_snap_rect(
    work: Rect,
    pos: crate::types::WindowSnapPosition,
    gap_px: i32,
    outer_margin_px: i32,
) -> Rect {
    use crate::types::WindowSnapPosition;
    let m = outer_margin_px.max(0);
    let g = gap_px.max(0);
    let ux = work.x + m;
    let uy = work.y + m;
    let uw = (work.width - m * 2).max(200);
    let uh = (work.height - m * 2).max(160);
    let hw = ((uw - g) / 2).max(100);
    let hh = ((uh - g) / 2).max(80);
    match pos {
        WindowSnapPosition::LeftHalf => Rect {
            x: ux,
            y: uy,
            width: hw,
            height: uh,
        },
        WindowSnapPosition::RightHalf => Rect {
            x: ux + hw + g,
            y: uy,
            width: hw,
            height: uh,
        },
        WindowSnapPosition::TopHalf => Rect {
            x: ux,
            y: uy,
            width: uw,
            height: hh,
        },
        WindowSnapPosition::BottomHalf => Rect {
            x: ux,
            y: uy + hh + g,
            width: uw,
            height: hh,
        },
        WindowSnapPosition::TopLeftQuarter => Rect {
            x: ux,
            y: uy,
            width: hw,
            height: hh,
        },
        WindowSnapPosition::TopRightQuarter => Rect {
            x: ux + hw + g,
            y: uy,
            width: hw,
            height: hh,
        },
        WindowSnapPosition::BottomLeftQuarter => Rect {
            x: ux,
            y: uy + hh + g,
            width: hw,
            height: hh,
        },
        WindowSnapPosition::BottomRightQuarter => Rect {
            x: ux + hw + g,
            y: uy + hh + g,
            width: hw,
            height: hh,
        },
        WindowSnapPosition::Maximize => Rect {
            x: ux,
            y: uy,
            width: uw,
            height: uh,
        },
        WindowSnapPosition::Center | WindowSnapPosition::Restore => {
            let cw = ((uw as f32) * 0.72).round() as i32;
            let ch = ((uh as f32) * 0.78).round() as i32;
            Rect {
                x: ux + (uw - cw) / 2,
                y: uy + (uh - ch) / 2,
                width: cw,
                height: ch,
            }
        }
    }
}

/// Snaps the currently focused top-level window onto its monitor's work area.
pub fn snap_foreground_window(
    pos: crate::types::WindowSnapPosition,
    gap_px: i32,
    outer_margin_px: i32,
) -> WinBridgeResult<Rect> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, SW_RESTORE, SWP_NOACTIVATE, SWP_NOZORDER, ShowWindow,
    };

    // SAFETY: reads foreground HWND and its nearest monitor work area, then calls SetWindowPos.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return Err(WinBridgeError::Unsupported(
                "No active foreground window".to_string(),
            ));
        }
        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        if !GetMonitorInfoW(hmon, &mut mi).as_bool() {
            return Err(WinBridgeError::OsError(
                "GetMonitorInfoW failed".to_string(),
            ));
        }
        let work = Rect {
            x: mi.rcWork.left,
            y: mi.rcWork.top,
            width: mi.rcWork.right - mi.rcWork.left,
            height: mi.rcWork.bottom - mi.rcWork.top,
        };
        let target = compute_snap_rect(work, pos, gap_px, outer_margin_px);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        SetWindowPos(
            hwnd,
            None,
            target.x,
            target.y,
            target.width,
            target.height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|e| WinBridgeError::OsError(format!("SetWindowPos snap failed: {e}")))?;
        Ok(target)
    }
}

/// Enumerates visible top-level windows with non-empty titles for dock previews and switcher UI.
pub fn list_open_windows() -> WinBridgeResult<Vec<crate::types::WindowSummary>> {
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, IsZoomed,
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: lparam points to a live Vec<WindowSummary> for the duration of EnumWindows.
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return true.into();
            }
            let mut title_buf = [0u16; 256];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            if title_len <= 0 {
                return true.into();
            }
            let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
            let mut cls_buf = [0u16; 128];
            let cls_len = GetClassNameW(hwnd, &mut cls_buf);
            let class_name = if cls_len > 0 {
                String::from_utf16_lossy(&cls_buf[..cls_len as usize])
            } else {
                String::new()
            };
            if matches!(
                class_name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return true.into();
            }
            let mut pid = 0u32;
            let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let list = &mut *(lparam.0 as *mut Vec<crate::types::WindowSummary>);
            list.push(crate::types::WindowSummary {
                hwnd: hwnd.0 as isize,
                title,
                class_name,
                process_id: pid,
                minimized: IsIconic(hwnd).as_bool(),
                maximized: IsZoomed(hwnd).as_bool(),
            });
            true.into()
        }
    }

    let mut list: Vec<crate::types::WindowSummary> = Vec::new();
    // SAFETY: EnumWindows invokes enum_proc synchronously on this thread with valid Vec pointer.
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM((&mut list as *mut _) as isize));
    }
    Ok(list)
}

/// Restores (if minimized) and focuses a top-level window handle.
pub fn focus_window(hwnd_val: isize) -> WinBridgeResult<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
    // SAFETY: restores and requests foreground focus for a window handle.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

/// Politely requests closing a top-level window (`WM_CLOSE`).
pub fn close_window(hwnd_val: isize) -> WinBridgeResult<()> {
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
    let hwnd = HWND(hwnd_val as *mut core::ffi::c_void);
    // SAFETY: posts standard WM_CLOSE message asynchronously.
    unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .map_err(|e| WinBridgeError::OsError(format!("PostMessageW(WM_CLOSE) failed: {e}")))
}

/// Reads the current Windows desktop wallpaper path (`SPI_GETDESKWALLPAPER`).
pub fn get_desktop_wallpaper_path() -> WinBridgeResult<String> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut buf = [0u16; 1024];
    // SAFETY: passes a fixed UTF-16 buffer of length 1024 to SPI_GETDESKWALLPAPER.
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .map_err(|e| WinBridgeError::OsError(format!("SPI_GETDESKWALLPAPER failed: {e}")))?;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Ok(String::from_utf16_lossy(&buf[..end]))
}

/// Applies an image file as the Windows desktop wallpaper (`SPI_SETDESKWALLPAPER`).
pub fn set_desktop_wallpaper_path(path: &str) -> WinBridgeResult<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_SETDESKWALLPAPER, SPIF_SENDWININICHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
    };
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    wide.push(0);
    // SAFETY: NUL-terminated UTF-16 path string passed to SPI_SETDESKWALLPAPER.
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut core::ffi::c_void),
            SPIF_UPDATEINIFILE | SPIF_SENDWININICHANGE,
        )
        .map_err(|e| WinBridgeError::OsError(format!("SPI_SETDESKWALLPAPER failed: {e}")))
    }
}

const FONTS_REG_SUBKEY: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts");
const FONT_SUBSTITUTES_SUBKEY: PCWSTR =
    w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes");

fn to_wide_null(text: &str) -> Vec<u16> {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    wide
}

fn read_hklm_reg_sz_values(
    subkey: PCWSTR,
    names: &[String],
) -> WinBridgeResult<Vec<(String, Option<String>)>> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };
    let mut key = HKEY::default();
    // SAFETY: opens HKLM subkey read-only with 64-bit view.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey,
            Some(0),
            KEY_READ | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if status.is_err() {
        return Err(WinBridgeError::OsError(format!(
            "RegOpenKeyExW(read) failed: {status:?}"
        )));
    }
    let mut results = Vec::with_capacity(names.len());
    for name in names {
        let wide_name = to_wide_null(name);
        let mut size: u32 = 0;
        // SAFETY: queries required byte length for named value.
        let q1 = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                None,
                None,
                Some(&mut size),
            )
        };
        if q1.is_err() || size == 0 {
            results.push((name.clone(), None));
            continue;
        }
        let mut buf = vec![0u8; size as usize];
        // SAFETY: fills allocated buffer of length `size` bytes.
        let q2 = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                None,
                Some(buf.as_mut_ptr()),
                Some(&mut size),
            )
        };
        if q2.is_err() {
            results.push((name.clone(), None));
            continue;
        }
        let words: Vec<u16> = buf[..(size as usize).min(buf.len())]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
        results.push((name.clone(), Some(String::from_utf16_lossy(&words[..end]))));
    }
    // SAFETY: closes key opened above.
    unsafe {
        let _ = RegCloseKey(key);
    }
    Ok(results)
}

fn write_hklm_reg_sz_values(
    subkey: PCWSTR,
    entries: &[(String, Option<String>)],
) -> WinBridgeResult<()> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WOW64_64KEY, REG_SZ, RegCloseKey,
        RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    };
    let mut key = HKEY::default();
    // SAFETY: opens HKLM subkey for value writes in 64-bit view.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey,
            Some(0),
            KEY_SET_VALUE | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if status.is_err() {
        return Err(WinBridgeError::OsError(format!(
            "RegOpenKeyExW(write) failed (administrator privileges required): {status:?}"
        )));
    }
    for (name, value) in entries {
        let wide_name = to_wide_null(name);
        match value {
            Some(text) => {
                let wide_val = to_wide_null(text);
                // SAFETY: `wide_val` is NUL-terminated UTF-16 alive for the duration of the call.
                let bytes = unsafe {
                    std::slice::from_raw_parts(wide_val.as_ptr().cast::<u8>(), wide_val.len() * 2)
                };
                // SAFETY: writes REG_SZ value to opened HKLM key.
                let st = unsafe {
                    RegSetValueExW(
                        key,
                        PCWSTR(wide_name.as_ptr()),
                        Some(0),
                        REG_SZ,
                        Some(bytes),
                    )
                };
                if st.is_err() {
                    unsafe {
                        let _ = RegCloseKey(key);
                    }
                    return Err(WinBridgeError::OsError(format!(
                        "RegSetValueExW('{name}') failed: {st:?}"
                    )));
                }
            }
            None => {
                // SAFETY: ignores missing value errors when deleting obsolete entries.
                unsafe {
                    let _ = RegDeleteValueW(key, PCWSTR(wide_name.as_ptr()));
                }
            }
        }
    }
    // SAFETY: closes key opened above.
    unsafe {
        let _ = RegCloseKey(key);
    }
    Ok(())
}

/// Returns `true` when the current process runs with elevated administrator privileges.
#[must_use]
pub fn is_elevated_admin() -> bool {
    use windows::Win32::UI::Shell::IsUserAnAdmin;
    // SAFETY: stateless Win32 privilege check.
    unsafe { IsUserAnAdmin().as_bool() }
}

/// Reads true Windows `(major_version, build_number)` from `HKLM\...\CurrentVersion`.
#[must_use]
pub fn windows_version_info() -> (u32, u32) {
    let Ok(vals) = read_hklm_reg_sz_values(
        w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
        &["CurrentBuildNumber".to_string()],
    ) else {
        return (10, 0);
    };
    let build = vals
        .first()
        .and_then(|(_, v)| v.as_deref())
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    (10, build)
}

/// Reads values from `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`.
pub fn read_system_font_registry(
    names: &[String],
) -> WinBridgeResult<Vec<(String, Option<String>)>> {
    read_hklm_reg_sz_values(FONTS_REG_SUBKEY, names)
}

/// Writes or deletes values under `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts`.
pub fn write_system_font_registry(entries: &[(String, Option<String>)]) -> WinBridgeResult<()> {
    write_hklm_reg_sz_values(FONTS_REG_SUBKEY, entries)
}

/// Reads values from `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes`.
pub fn read_font_substitutes(names: &[String]) -> WinBridgeResult<Vec<(String, Option<String>)>> {
    read_hklm_reg_sz_values(FONT_SUBSTITUTES_SUBKEY, names)
}

/// Writes or deletes values under `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\FontSubstitutes`.
pub fn write_font_substitutes(entries: &[(String, Option<String>)]) -> WinBridgeResult<()> {
    write_hklm_reg_sz_values(FONT_SUBSTITUTES_SUBKEY, entries)
}

/// Schedules a file swap during Windows boot (`MoveFileExW` with `MOVEFILE_DELAY_UNTIL_REBOOT`).
pub fn schedule_file_replace_on_reboot(source: &Path, destination: &Path) -> WinBridgeResult<()> {
    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_DELAY_UNTIL_REBOOT, MOVEFILE_REPLACE_EXISTING, MoveFileExW,
    };
    let src_w = to_wide_null(&source.to_string_lossy());
    let dst_w = to_wide_null(&destination.to_string_lossy());
    // SAFETY: passes valid NUL-terminated UTF-16 paths to MoveFileExW.
    unsafe {
        MoveFileExW(
            PCWSTR(src_w.as_ptr()),
            PCWSTR(dst_w.as_ptr()),
            MOVEFILE_DELAY_UNTIL_REBOOT | MOVEFILE_REPLACE_EXISTING,
        )
    }
    .map_err(|e| WinBridgeError::OsError(format!("MoveFileExW(DELAY_UNTIL_REBOOT) failed: {e}")))
}

/// Inspects `PendingFileRenameOperations` under Session Manager for queued font swaps.
pub fn has_pending_font_file_renames(markers: &[&str]) -> WinBridgeResult<bool> {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, RegCloseKey, RegOpenKeyExW,
        RegQueryValueExW,
    };
    let mut key = HKEY::default();
    // SAFETY: read-only access to Session Manager key.
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!(r"SYSTEM\CurrentControlSet\Control\Session Manager"),
            Some(0),
            KEY_READ | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if status.is_err() {
        return Ok(false);
    }
    let mut size: u32 = 0;
    // SAFETY: query buffer size for REG_MULTI_SZ.
    let q1 = unsafe {
        RegQueryValueExW(
            key,
            w!("PendingFileRenameOperations"),
            None,
            None,
            None,
            Some(&mut size),
        )
    };
    if q1.is_err() || size == 0 {
        unsafe {
            let _ = RegCloseKey(key);
        }
        return Ok(false);
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: read REG_MULTI_SZ payload into sized buffer.
    let q2 = unsafe {
        RegQueryValueExW(
            key,
            w!("PendingFileRenameOperations"),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    if q2.is_err() {
        return Ok(false);
    }
    let words: Vec<u16> = buf[..(size as usize).min(buf.len())]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let lower = String::from_utf16_lossy(&words).to_lowercase();
    Ok(markers.iter().any(|m| lower.contains(&m.to_lowercase())))
}

/// Broadcasts `WM_FONTCHANGE` to all top-level windows with a 5-second timeout.
pub fn broadcast_font_change() -> WinBridgeResult<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_FONTCHANGE,
    };
    let mut result: usize = 0;
    // SAFETY: broadcasts WM_FONTCHANGE with SMTO_ABORTIFHUNG timeout protection.
    let ret = unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_FONTCHANGE,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            5000,
            Some(&mut result),
        )
    };
    Ok(ret.0 != 0)
}
