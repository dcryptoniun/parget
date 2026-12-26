//! Wallpaper UX & visual verification helpers:
//! - [`TryOnDesktopSession`]: 60-second temporary preview with automatic revert.
//! - [`PlaylistPlayer`]: timed rotation and deterministic shuffle across wallpaper lists.
//! - [`apply_adjustments`]: per-wallpaper brightness, contrast, saturation, hue shift, and flip.
//! - [`compare_images`] / [`compare_image_files`]: visual regression diffing with diff PNG output.

use image::{Rgb, RgbImage};
use parget_core::{WallpaperAdjustments, WallpaperFit, WallpaperPlaylist};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Temporary "Try on Desktop" preview session that automatically reverts if not kept.
#[derive(Debug, Clone, PartialEq)]
pub struct TryOnDesktopSession {
    /// Previously active wallpaper ID restored on revert or expiry.
    pub previous_wallpaper: String,
    /// Temporary wallpaper ID currently being previewed.
    pub preview_wallpaper: String,
    /// Seconds left before automatic revert.
    pub remaining_secs: f32,
}

impl TryOnDesktopSession {
    /// Default auto-revert countdown (60 seconds).
    pub const DEFAULT_DURATION_SECS: f32 = 60.0;

    /// Begins a preview session replacing `previous` with `preview` for `duration_secs`.
    #[must_use]
    pub fn start(
        previous: impl Into<String>,
        preview: impl Into<String>,
        duration_secs: f32,
    ) -> Self {
        Self {
            previous_wallpaper: previous.into(),
            preview_wallpaper: preview.into(),
            remaining_secs: duration_secs.clamp(5.0, 600.0),
        }
    }

    /// Advances the countdown; returns `Some(previous_wallpaper)` when expired.
    pub fn tick(&mut self, dt_secs: f32) -> Option<String> {
        self.remaining_secs -= dt_secs.max(0.0);
        if self.remaining_secs <= 0.0 {
            Some(self.previous_wallpaper.clone())
        } else {
            None
        }
    }
}

/// Stateful controller advancing timed wallpaper playlists with optional shuffle.
#[derive(Debug, Clone, Default)]
pub struct PlaylistPlayer {
    /// Current index into `playlist.items`.
    pub index: usize,
    elapsed_secs: f32,
    rng_state: u64,
}

impl PlaylistPlayer {
    /// Creates a new player with a deterministic seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self {
            index: 0,
            elapsed_secs: 0.0,
            rng_state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    /// Advances elapsed timer; returns the newly selected wallpaper ID when rotation fires.
    pub fn tick(&mut self, dt_secs: f32, playlist: &WallpaperPlaylist) -> Option<String> {
        if !playlist.enabled || playlist.items.len() <= 1 {
            return None;
        }
        let interval = playlist.interval_secs.max(10) as f32;
        self.elapsed_secs += dt_secs.max(0.0);
        if self.elapsed_secs >= interval {
            self.elapsed_secs = 0.0;
            return self.next(playlist);
        }
        None
    }

    /// Steps to the next wallpaper (shuffled if `playlist.shuffle` is enabled).
    pub fn next(&mut self, playlist: &WallpaperPlaylist) -> Option<String> {
        let len = playlist.items.len();
        if len == 0 {
            return None;
        }
        self.elapsed_secs = 0.0;
        if playlist.shuffle && len > 1 {
            let offset = 1 + (self.next_u64() as usize % (len - 1));
            self.index = (self.index + offset) % len;
        } else {
            self.index = (self.index + 1) % len;
        }
        playlist.items.get(self.index).cloned()
    }

    /// Steps to the previous wallpaper in sequence.
    pub fn prev(&mut self, playlist: &WallpaperPlaylist) -> Option<String> {
        let len = playlist.items.len();
        if len == 0 {
            return None;
        }
        self.elapsed_secs = 0.0;
        self.index = if self.index == 0 {
            len - 1
        } else {
            self.index - 1
        };
        playlist.items.get(self.index).cloned()
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }
}

/// Applies per-wallpaper brightness, contrast, saturation, hue shift, and H/V flip to an RGB frame.
#[must_use]
pub fn apply_adjustments(img: &RgbImage, adj: &WallpaperAdjustments) -> RgbImage {
    let is_identity = (adj.brightness - 1.0).abs() < 1e-3
        && (adj.contrast - 1.0).abs() < 1e-3
        && (adj.saturation - 1.0).abs() < 1e-3
        && adj.hue_shift_deg.abs() < 0.5
        && !adj.flip_horizontal
        && !adj.flip_vertical;
    if is_identity {
        return img.clone();
    }

    let (w, h) = img.dimensions();
    let mut out = RgbImage::new(w, h);
    let bright = adj.brightness.clamp(0.2, 2.0);
    let contrast = adj.contrast.clamp(0.2, 2.0);
    let sat = adj.saturation.clamp(0.0, 2.5);
    let hue_rad = adj.hue_shift_deg.clamp(-180.0, 180.0).to_radians();
    let cos_h = hue_rad.cos();
    let sin_h = hue_rad.sin();

    for y in 0..h {
        let sy = if adj.flip_vertical { h - 1 - y } else { y };
        for x in 0..w {
            let sx = if adj.flip_horizontal { w - 1 - x } else { x };
            let px = img.get_pixel(sx, sy);
            let mut r = f32::from(px[0]) / 255.0;
            let mut g = f32::from(px[1]) / 255.0;
            let mut b = f32::from(px[2]) / 255.0;

            // Brightness & contrast around mid-gray.
            r = ((r - 0.5) * contrast + 0.5) * bright;
            g = ((g - 0.5) * contrast + 0.5) * bright;
            b = ((b - 0.5) * contrast + 0.5) * bright;

            // Optional hue rotation in YIQ space.
            if adj.hue_shift_deg.abs() >= 0.5 {
                let y_l = 0.299 * r + 0.587 * g + 0.114 * b;
                let i_c = 0.596 * r - 0.274 * g - 0.322 * b;
                let q_c = 0.211 * r - 0.523 * g + 0.312 * b;
                let i2 = i_c * cos_h - q_c * sin_h;
                let q2 = i_c * sin_h + q_c * cos_h;
                r = y_l + 0.956 * i2 + 0.621 * q2;
                g = y_l - 0.272 * i2 - 0.647 * q2;
                b = y_l - 1.106 * i2 + 1.703 * q2;
            }

            // Saturation blend against Rec.709 luminance.
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            r = luma + (r - luma) * sat;
            g = luma + (g - luma) * sat;
            b = luma + (b - luma) * sat;

            out.put_pixel(
                x,
                y,
                Rgb([
                    (r.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (g.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (b.clamp(0.0, 1.0) * 255.0).round() as u8,
                ]),
            );
        }
    }
    out
}

/// Summary report emitted by [`compare_images`] / [`compare_image_files`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageDiffReport {
    /// Image width compared.
    pub width: u32,
    /// Image height compared.
    pub height: u32,
    /// Mean absolute channel error (`0.0..=255.0`).
    pub mae: f32,
    /// Root mean squared channel error (`0.0..=255.0`).
    pub rmse: f32,
    /// Maximum single-channel absolute delta (`0..=255`).
    pub max_diff: u8,
    /// Number of pixels whose max channel delta exceeded `per_pixel_tolerance`.
    pub diff_pixels: u64,
    /// Total compared pixels.
    pub total_pixels: u64,
    /// True if `rmse <= rmse_threshold`.
    pub passed: bool,
}

/// Compares two equally sized RGB images and produces an amplified diff visualization image.
#[must_use]
pub fn compare_images(
    reference: &RgbImage,
    actual: &RgbImage,
    per_pixel_tolerance: u8,
    rmse_threshold: f32,
) -> (ImageDiffReport, RgbImage) {
    let w = reference.width().min(actual.width());
    let h = reference.height().min(actual.height());
    let mut diff_img = RgbImage::new(w, h);
    let mut sum_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let mut max_diff = 0u8;
    let mut diff_pixels = 0u64;
    let total_pixels = u64::from(w) * u64::from(h);

    for y in 0..h {
        for x in 0..w {
            let a = reference.get_pixel(x, y);
            let b = actual.get_pixel(x, y);
            let dr = a[0].abs_diff(b[0]);
            let dg = a[1].abs_diff(b[1]);
            let db = a[2].abs_diff(b[2]);
            let pmax = dr.max(dg).max(db);
            max_diff = max_diff.max(pmax);
            if pmax > per_pixel_tolerance {
                diff_pixels += 1;
            }
            sum_abs += f64::from(dr) + f64::from(dg) + f64::from(db);
            sum_sq += f64::from(u32::from(dr) * u32::from(dr))
                + f64::from(u32::from(dg) * u32::from(dg))
                + f64::from(u32::from(db) * u32::from(db));

            // Dim matched pixels to dark slate; highlight deltas in crisp cyan-magenta heat.
            let vis = if pmax <= per_pixel_tolerance {
                let lum = ((u16::from(a[0]) + u16::from(a[1]) + u16::from(a[2])) / 12) as u8;
                Rgb([lum, lum, lum.saturating_add(4)])
            } else {
                let amp = pmax.saturating_mul(4);
                Rgb([amp, 48, 220])
            };
            diff_img.put_pixel(x, y, vis);
        }
    }

    let channels = (total_pixels * 3).max(1) as f64;
    let mae = (sum_abs / channels) as f32;
    let rmse = (sum_sq / channels).sqrt() as f32;
    let report = ImageDiffReport {
        width: w,
        height: h,
        mae,
        rmse,
        max_diff,
        diff_pixels,
        total_pixels,
        passed: rmse <= rmse_threshold,
    };
    (report, diff_img)
}

/// Loads two image files from disk, computes visual diff metrics, and optionally saves the diff PNG.
pub fn compare_image_files(
    reference_path: &Path,
    actual_path: &Path,
    diff_out: Option<&Path>,
    rmse_threshold: f32,
) -> Result<ImageDiffReport, image::ImageError> {
    let ref_img = image::open(reference_path)?.to_rgb8();
    let act_img = image::open(actual_path)?.to_rgb8();
    let (report, diff_img) = compare_images(&ref_img, &act_img, 2, rmse_threshold);
    if let Some(out) = diff_out {
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        diff_img.save(out)?;
    }
    Ok(report)
}

/// Asset kind discovered while scanning a local wallpaper directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallpaperAssetKind {
    /// Static raster image (`png`, `jpg`, `jpeg`, `webp`, `bmp`).
    Image,
    /// Looping video asset (`mp4`, `webm`, `mkv`, `mov`, `gif`).
    Video,
    /// WGSL shader source (`.wgsl`).
    Shader,
    /// Packaged Parget wallpaper bundle (`.pgwall`).
    Package,
}

/// Discovered wallpaper file entry returned by [`scan_wallpaper_folder`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScannedWallpaperEntry {
    /// Display name derived from file stem.
    pub name: String,
    /// Absolute or resolved file path.
    pub path: PathBuf,
    /// Detected wallpaper kind.
    pub kind: WallpaperAssetKind,
    /// File size in bytes.
    pub size_bytes: u64,
}

/// Scans a directory for supported wallpaper assets (bounded to `max_entries`).
#[must_use]
pub fn scan_wallpaper_folder(dir: &Path, max_entries: usize) -> Vec<ScannedWallpaperEntry> {
    let limit = max_entries.clamp(1, 2000);
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    for entry in read_dir.flatten() {
        if results.len() >= limit {
            break;
        }
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let kind = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "bmp" => WallpaperAssetKind::Image,
            "mp4" | "webm" | "mkv" | "mov" | "gif" => WallpaperAssetKind::Video,
            "wgsl" => WallpaperAssetKind::Shader,
            "pgwall" => WallpaperAssetKind::Package,
            _ => continue,
        };
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("wallpaper")
            .to_string();
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        results.push(ScannedWallpaperEntry {
            name,
            path,
            kind,
            size_bytes,
        });
    }
    results.sort_by_key(|a| a.name.to_lowercase());
    results
}

/// Fits a source RGB frame into target monitor dimensions using the configured [`WallpaperFit`].
#[must_use]
pub fn apply_wallpaper_fit(
    img: &RgbImage,
    target_w: u32,
    target_h: u32,
    fit: WallpaperFit,
) -> RgbImage {
    let tw = target_w.max(1);
    let th = target_h.max(1);
    let (sw, sh) = img.dimensions();
    if sw == 0 || sh == 0 {
        return RgbImage::new(tw, th);
    }
    if sw == tw
        && sh == th
        && matches!(
            fit,
            WallpaperFit::Fill | WallpaperFit::Fit | WallpaperFit::Stretch | WallpaperFit::Center
        )
    {
        return img.clone();
    }

    let mut out = RgbImage::from_pixel(tw, th, Rgb([10, 12, 18]));
    match fit {
        WallpaperFit::Tile => {
            for y in 0..th {
                let sy = y % sh;
                for x in 0..tw {
                    out.put_pixel(x, y, *img.get_pixel(x % sw, sy));
                }
            }
        }
        WallpaperFit::Center => {
            let ox = (tw as i64 - sw as i64) / 2;
            let oy = (th as i64 - sh as i64) / 2;
            for y in 0..th {
                let sy = y as i64 - oy;
                if sy < 0 || sy >= sh as i64 {
                    continue;
                }
                for x in 0..tw {
                    let sx = x as i64 - ox;
                    if sx < 0 || sx >= sw as i64 {
                        continue;
                    }
                    out.put_pixel(x, y, *img.get_pixel(sx as u32, sy as u32));
                }
            }
        }
        WallpaperFit::Stretch => {
            for y in 0..th {
                let sy =
                    ((u64::from(y) * u64::from(sh)) / u64::from(th)).min(u64::from(sh - 1)) as u32;
                for x in 0..tw {
                    let sx = ((u64::from(x) * u64::from(sw)) / u64::from(tw)).min(u64::from(sw - 1))
                        as u32;
                    out.put_pixel(x, y, *img.get_pixel(sx, sy));
                }
            }
        }
        WallpaperFit::Fit => {
            let scale = (tw as f64 / sw as f64).min(th as f64 / sh as f64);
            let rw = ((sw as f64 * scale).round() as u32).clamp(1, tw);
            let rh = ((sh as f64 * scale).round() as u32).clamp(1, th);
            let ox = (tw - rw) / 2;
            let oy = (th - rh) / 2;
            for y in 0..rh {
                let sy =
                    ((u64::from(y) * u64::from(sh)) / u64::from(rh)).min(u64::from(sh - 1)) as u32;
                for x in 0..rw {
                    let sx = ((u64::from(x) * u64::from(sw)) / u64::from(rw)).min(u64::from(sw - 1))
                        as u32;
                    out.put_pixel(ox + x, oy + y, *img.get_pixel(sx, sy));
                }
            }
        }
        WallpaperFit::Fill => {
            let scale = (tw as f64 / sw as f64).max(th as f64 / sh as f64);
            let crop_w = ((tw as f64 / scale).round() as u32).clamp(1, sw);
            let crop_h = ((th as f64 / scale).round() as u32).clamp(1, sh);
            let ox = (sw - crop_w) / 2;
            let oy = (sh - crop_h) / 2;
            for y in 0..th {
                let sy = ox_add(
                    oy,
                    ((u64::from(y) * u64::from(crop_h)) / u64::from(th)) as u32,
                    sh - 1,
                );
                for x in 0..tw {
                    let sx = ox_add(
                        ox,
                        ((u64::from(x) * u64::from(crop_w)) / u64::from(tw)) as u32,
                        sw - 1,
                    );
                    out.put_pixel(x, y, *img.get_pixel(sx, sy));
                }
            }
        }
    }
    out
}

#[inline]
fn ox_add(base: u32, offset: u32, max_idx: u32) -> u32 {
    base.saturating_add(offset).min(max_idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn try_on_desktop_reverts_on_expiry() {
        let mut session = TryOnDesktopSession::start("aurora-mesh", "basalt-waves", 30.0);
        assert_eq!(session.tick(10.0), None);
        assert_eq!(session.tick(25.0).as_deref(), Some("aurora-mesh"));
    }

    #[test]
    fn playlist_advances_sequential_and_shuffled() {
        let playlist = WallpaperPlaylist {
            items: vec!["a".into(), "b".into(), "c".into()],
            interval_secs: 10,
            enabled: true,
            shuffle: false,
            ..WallpaperPlaylist::default()
        };
        let mut player = PlaylistPlayer::new(42);
        assert_eq!(player.tick(5.0, &playlist), None);
        assert_eq!(player.tick(6.0, &playlist).as_deref(), Some("b"));
        assert_eq!(player.prev(&playlist).as_deref(), Some("a"));

        let shuffled = WallpaperPlaylist {
            shuffle: true,
            ..playlist
        };
        let picked = player.next(&shuffled).expect("shuffled pick");
        assert_ne!(picked, "a");
    }

    #[test]
    fn adjustments_flip_and_compare_images_report_diff() {
        let mut img = RgbImage::from_pixel(8, 8, Rgb([100, 50, 200]));
        img.put_pixel(0, 0, Rgb([255, 255, 255]));
        let flipped = apply_adjustments(
            &img,
            &WallpaperAdjustments {
                flip_horizontal: true,
                brightness: 1.0,
                contrast: 1.0,
                saturation: 1.0,
                ..WallpaperAdjustments::default()
            },
        );
        assert_eq!(*flipped.get_pixel(7, 0), Rgb([255, 255, 255]));

        let (identical, _) = compare_images(&img, &img, 2, 1.0);
        assert!(identical.passed);
        assert_eq!(identical.diff_pixels, 0);

        let (diff, _) = compare_images(&img, &flipped, 2, 1.0);
        assert!(!diff.passed);
        assert_eq!(diff.diff_pixels, 2);
    }

    #[test]
    fn fit_modes_produce_target_dimensions_and_tile() {
        let mut src = RgbImage::from_pixel(4, 2, Rgb([10, 20, 30]));
        src.put_pixel(0, 0, Rgb([240, 100, 50]));
        let tiled = apply_wallpaper_fit(&src, 8, 4, WallpaperFit::Tile);
        assert_eq!(tiled.dimensions(), (8, 4));
        assert_eq!(*tiled.get_pixel(4, 2), Rgb([240, 100, 50]));

        let fitted = apply_wallpaper_fit(&src, 8, 8, WallpaperFit::Fit);
        assert_eq!(fitted.dimensions(), (8, 8));
        assert_eq!(*fitted.get_pixel(0, 0), Rgb([10, 12, 18])); // letterbox

        let filled = apply_wallpaper_fit(&src, 8, 8, WallpaperFit::Fill);
        assert_eq!(filled.dimensions(), (8, 8));
    }

    #[test]
    fn scan_wallpaper_folder_filters_supported_assets() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("alpha.png"), b"png").expect("write");
        std::fs::write(dir.path().join("beta.wgsl"), b"@fragment").expect("write");
        std::fs::write(dir.path().join("gamma.mp4"), b"mp4").expect("write");
        std::fs::write(dir.path().join("delta.pgwall"), b"zip").expect("write");
        std::fs::write(dir.path().join("ignore.txt"), b"txt").expect("write");

        let found = scan_wallpaper_folder(dir.path(), 50);
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].name, "alpha");
        assert_eq!(found[0].kind, WallpaperAssetKind::Image);
        assert_eq!(found[1].kind, WallpaperAssetKind::Shader);
        assert_eq!(found[2].kind, WallpaperAssetKind::Package);
        assert_eq!(found[3].kind, WallpaperAssetKind::Video);
    }
}
