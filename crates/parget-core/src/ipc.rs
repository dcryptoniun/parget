//! Typed IPC protocol between `parget` CLI, `ui-hub`, and `worker-wallpaper`.

use crate::error::Result;
use serde::{Deserialize, Serialize};

/// Named IPC endpoint identifier.
#[must_use]
pub fn ipc_endpoint_name() -> String {
    #[cfg(target_os = "windows")]
    {
        r"\\.\pipe\com.mayank.parget.ipc".to_string()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
        format!("{runtime_dir}/com.mayank.parget.ipc")
    }
}

/// Commands sent over IPC to the running Parget host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum IpcCommand {
    /// Ping the host and report version/health.
    Ping,
    /// Set wallpaper on an optional monitor index (`None` = all / default).
    WallpaperSet {
        /// Path or bundle ID of `.pgwall`.
        path: String,
        /// Optional monitor index (1-based as used by CLI).
        monitor: Option<usize>,
    },
    /// Pause live wallpaper rendering.
    WallpaperPause,
    /// Resume live wallpaper rendering.
    WallpaperResume,
    /// Load a named profile (e.g., `gaming`, `work`, `oled-night`, `battery`).
    ProfileLoad {
        /// Profile ID.
        id: String,
    },
    /// Install a `.pg*` package bundle.
    PackageInstall {
        /// Path to the `.pg*` file.
        path: String,
    },
    /// Toggle Quick Command Palette visibility.
    PaletteToggle,
    /// Toggle native Power Menu Flyout visibility.
    PowerFlyoutToggle,
    /// Toggle custom Start Menu visibility.
    StartMenuToggle,
    /// Advance to the next wallpaper in the active playlist.
    WallpaperNext,
    /// Toggle wallpaper audio mute.
    WallpaperMuteToggle,
    /// Toggle desktop icon visibility.
    ToggleDesktopIcons,
    /// Snap the focused window (`left`, `right`, `top`, `bottom`, `tl`, `tr`, `bl`, `br`, `max`, `center`).
    WindowSnap {
        /// Destination snap key.
        position: String,
    },
    /// Render and apply a procedural time-of-day ambient scene.
    SceneApply {
        /// Scene slug ID.
        id: String,
        /// Optional time-of-day hour override (`0.0..=24.0`).
        hour: Option<f32>,
    },
    /// Restore the user's backed-up original desktop wallpaper.
    WallpaperRestoreOriginal,
    /// Query current system font manager status.
    FontStatus,
    /// Restore backed-up original system fonts.
    FontRestore,
    /// Immediately restore stock Windows taskbar (`Ctrl+Alt+Shift+R`).
    PanicRestoreTaskbar,
    /// Request live diagnostics snapshot.
    Diagnostics,
    /// Ask host to gracefully exit.
    Shutdown,
}

/// Responses returned by the Parget host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum IpcResponse {
    /// Operation succeeded.
    Ok {
        /// Human-readable message.
        message: String,
        /// Optional structured JSON payload.
        data: Option<serde_json::Value>,
    },
    /// Operation failed.
    Error {
        /// Error details.
        message: String,
    },
}

/// Asynchronous events broadcast by the host or workers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum IpcEvent {
    /// Wallpaper playback state changed.
    WallpaperStateChanged {
        /// True when paused.
        paused: bool,
        /// Reason for pause/resume.
        reason: String,
    },
    /// Active profile switched.
    ProfileChanged {
        /// Profile ID.
        id: String,
    },
    /// Hardware fallback engaged or cleared.
    RendererBackendChanged {
        /// True when running software fallback.
        software_fallback: bool,
    },
    /// Stock Windows taskbar was restored.
    TaskbarRestored {
        /// Reason (`exit`, `panic`, `hotkey`, `manual`).
        reason: String,
    },
}

/// Encode an IPC message as a single newline-delimited JSON frame.
pub fn encode_line<T: Serialize>(value: &T) -> Result<String> {
    let mut s = serde_json::to_string(value)?;
    s.push('\n');
    Ok(s)
}

/// Decode a single JSON-line IPC frame.
pub fn decode_line<T: for<'de> Deserialize<'de>>(line: &str) -> Result<T> {
    Ok(serde_json::from_str(line.trim())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_command_round_trips() {
        let cmd = IpcCommand::WallpaperSet {
            path: "aurora.pgwall".to_string(),
            monitor: Some(1),
        };
        let encoded = encode_line(&cmd).expect("encode");
        let decoded: IpcCommand = decode_line(&encoded).expect("decode");
        assert_eq!(cmd, decoded);
    }
}
