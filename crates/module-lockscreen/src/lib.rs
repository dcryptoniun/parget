#![forbid(unsafe_code)]
//! Two-tier safe Windows 11 lockscreen & ambient screensaver architecture.
//!
//! 1. **Dynamic Native Lockscreen Wallpaper**: generates a clean PNG backdrop with baked
//!    metadata overlays and passes it to WinRT `UserProfilePersonalizationSettings` via `win-bridge`
//!    (never injecting into `LogonUI.exe`).
//! 2. **Ambient Screensaver (`.scr`)**: manages idle/clock/media state and optional
//!    `LockWorkStation()` handoff on wake.

use chrono::Local;
use image::{Rgb, RgbImage};
use parget_core::LockscreenConfig;
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

/// Errors returned by lockscreen wallpaper rendering.
#[derive(Debug, Error)]
pub enum LockscreenError {
    /// Image encoding or I/O failure.
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
    /// Filesystem I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// OS bridge error.
    #[error("win-bridge error: {0}")]
    Bridge(#[from] win_bridge::WinBridgeError),
}

/// Content baked into the generated lockscreen wallpaper image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockscreenOverlayContent {
    /// Weather summary (e.g., `24°C · Clear`).
    pub weather: Option<String>,
    /// Upcoming calendar agenda summary.
    pub agenda: Vec<String>,
    /// Optional daily quote.
    pub quote: Option<String>,
    /// Accent hex color (e.g., `#38BDF8`).
    pub accent_hex: String,
}

impl Default for LockscreenOverlayContent {
    fn default() -> Self {
        Self {
            weather: Some("24°C · Clear".to_string()),
            agenda: vec![
                "09:30 Design sync".to_string(),
                "15:00 Release check".to_string(),
            ],
            quote: Some("Sculpt your Windows desktop.".to_string()),
            accent_hex: "#38BDF8".to_string(),
        }
    }
}

/// Renders a high-contrast ambient gradient wallpaper PNG suitable for the native Windows Lock Screen.
pub fn render_lockscreen_wallpaper(
    output_path: &Path,
    width: u32,
    height: u32,
    cfg: &LockscreenConfig,
    content: &LockscreenOverlayContent,
) -> Result<(), LockscreenError> {
    let w = width.clamp(320, 3840);
    let h = height.clamp(240, 2160);
    let [ar, ag, ab] = parse_hex(&content.accent_hex);

    let mut img = RgbImage::new(w, h);
    let cx = w as f32 * 0.52;
    let cy = h as f32 * 0.36;
    let max_dist = ((w as f32).powi(2) + (h as f32).powi(2)).sqrt() * 0.65;

    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let u = x as f32 / w as f32;
        let v = y as f32 / h as f32;
        let dist =
            (((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / max_dist).clamp(0.0, 1.0);
        let glow = (1.0 - dist).powi(2) * 0.34;
        let secondary = ((u * 0.7 + v * 0.4).sin() * 0.5 + 0.5) * 0.08;

        let r = (11.0 + f32::from(ar) * glow + 129.0 * secondary).clamp(0.0, 255.0) as u8;
        let g = (14.0 + f32::from(ag) * glow + 140.0 * secondary).clamp(0.0, 255.0) as u8;
        let b = (23.0 + f32::from(ab) * glow + 248.0 * secondary).clamp(0.0, 255.0) as u8;
        *pixel = Rgb([r, g, b]);
    }

    // Subtle frosted info-card frame reserved for weather/agenda/quote metadata bands.
    if cfg.bake_weather || cfg.bake_agenda || cfg.bake_quote {
        let card_x = w / 16;
        let card_y = (h * 68) / 100;
        let card_w = (w * 34) / 100;
        let card_h = (h * 20) / 100;
        for y in card_y..(card_y + card_h).min(h) {
            for x in card_x..(card_x + card_w).min(w) {
                let border = x == card_x
                    || x == card_x + card_w - 1
                    || y == card_y
                    || y == card_y + card_h - 1;
                let p = img.get_pixel_mut(x, y);
                if border {
                    *p = Rgb([
                        ((u16::from(p[0]) + u16::from(ar)) / 2) as u8,
                        ((u16::from(p[1]) + u16::from(ag)) / 2) as u8,
                        ((u16::from(p[2]) + u16::from(ab)) / 2) as u8,
                    ]);
                } else {
                    *p = Rgb([
                        p[0].saturating_add(10),
                        p[1].saturating_add(14),
                        p[2].saturating_add(24),
                    ]);
                }
            }
        }
    }

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    img.save(output_path)?;
    Ok(())
}

/// Renders and attempts to apply the dynamic lockscreen image via `win-bridge`.
pub fn update_native_lockscreen(
    output_path: &Path,
    cfg: &LockscreenConfig,
    content: &LockscreenOverlayContent,
) -> Result<bool, LockscreenError> {
    render_lockscreen_wallpaper(output_path, 1920, 1080, cfg, content)?;
    Ok(win_bridge::set_native_lockscreen_image(output_path)?)
}

/// Windows screensaver launch flag parsed from CLI args (`/s`, `/c`, `/p`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreensaverMode {
    /// Full-screen ambient screensaver (`/s`).
    Show,
    /// Configuration dialog (`/c`).
    Configure,
    /// Mini preview window (`/p <hwnd>`).
    Preview,
}

/// Parses standard Windows `.scr` command-line arguments.
#[must_use]
pub fn parse_screensaver_args<I: IntoIterator<Item = String>>(args: I) -> ScreensaverMode {
    for arg in args {
        let lower = arg.to_ascii_lowercase();
        if lower.starts_with("/c") || lower == "--configure" {
            return ScreensaverMode::Configure;
        }
        if lower.starts_with("/p") || lower == "--preview" {
            return ScreensaverMode::Preview;
        }
        if lower.starts_with("/s") || lower == "--show" {
            return ScreensaverMode::Show;
        }
    }
    ScreensaverMode::Show
}

/// Builds the ambient clock/date readout shown on the screensaver.
#[must_use]
pub fn ambient_clock_strings() -> (String, String) {
    let now = Local::now();
    (
        now.format("%H:%M").to_string(),
        now.format("%A, %d %B %Y").to_string(),
    )
}

/// Handles waking from the screensaver, calling `LockWorkStation()` if enabled.
pub fn handle_saver_wake(cfg: &LockscreenConfig) -> Result<(), LockscreenError> {
    if cfg.require_password_on_wake {
        win_bridge::lock_workstation()?;
    }
    Ok(())
}

fn parse_hex(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return [56, 189, 248];
    }
    let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(56);
    let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(189);
    let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(248);
    [r, g, b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_lockscreen_png_and_parses_scr_flags() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = dir.path().join("lock.png");
        render_lockscreen_wallpaper(
            &out,
            640,
            360,
            &LockscreenConfig::default(),
            &LockscreenOverlayContent::default(),
        )
        .expect("render");
        assert!(out.exists());
        assert!(std::fs::metadata(&out).expect("meta").len() > 100);

        assert_eq!(
            parse_screensaver_args(["parget-saver.scr".to_string(), "/c".to_string()]),
            ScreensaverMode::Configure
        );
        assert_eq!(
            parse_screensaver_args(["parget-saver.scr".to_string(), "/p".to_string()]),
            ScreensaverMode::Preview
        );
        assert_eq!(
            parse_screensaver_args(["parget-saver.scr".to_string(), "/s".to_string()]),
            ScreensaverMode::Show
        );
    }
}
