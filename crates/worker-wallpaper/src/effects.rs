//! 2.5D depth-map parallax rasterizer, Slideshow transition engine, and Video playback state.

use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Supported hardware-decoded video wallpaper formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoFormat {
    /// MP4 (H.264 / HEVC / AV1).
    Mp4,
    /// WebM (VP9 / AV1).
    Webm,
    /// Matroska (MKV).
    Mkv,
    /// QuickTime (MOV).
    Mov,
}

/// Detects supported video wallpaper container format from file extension.
#[must_use]
pub fn detect_video_format(path: &Path) -> Option<VideoFormat> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" => Some(VideoFormat::Mp4),
        "webm" => Some(VideoFormat::Webm),
        "mkv" => Some(VideoFormat::Mkv),
        "mov" => Some(VideoFormat::Mov),
        _ => None,
    }
}

/// Video wallpaper playback state machine preserving position across smart pauses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoPlaybackState {
    /// Media path or URI.
    pub source: String,
    /// Detected format.
    pub format: VideoFormat,
    /// Current playback position in seconds.
    pub position_secs: f64,
    /// Total duration in seconds.
    pub duration_secs: f64,
    /// Playback speed multiplier.
    pub speed: f32,
    /// Seamless loop flag.
    pub looping: bool,
    /// Audio mute flag.
    pub muted: bool,
    /// Audio volume (`0.0..=1.0`).
    pub volume: f32,
    /// True while paused by user or smart-pause rule.
    pub paused: bool,
}

impl VideoPlaybackState {
    /// Advances playback timestamp cleanly when unpaused.
    pub fn tick(&mut self, dt_secs: f64) {
        if self.paused || self.duration_secs <= 0.001 {
            return;
        }
        self.position_secs += dt_secs.max(0.0) * f64::from(self.speed.clamp(0.1, 4.0));
        if self.looping {
            self.position_secs %= self.duration_secs;
        } else {
            self.position_secs = self.position_secs.min(self.duration_secs);
        }
    }
}

/// Transition curve used by [`SlideshowController`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SlideTransition {
    /// Smooth alpha crossfade.
    #[default]
    Crossfade,
    /// Horizontal wipe left-to-right.
    WipeLeft,
    /// Vertical wipe bottom-to-top.
    WipeUp,
    /// Soft radial iris wipe from center.
    Radial,
}

/// Manages slideshow ordering, timing, and transition blend progress (`0.0..=1.0`).
#[derive(Debug, Clone)]
pub struct SlideshowController {
    /// Ordered slide identifiers/paths.
    pub slides: Vec<String>,
    /// Current slide index.
    pub current: usize,
    /// Next slide index during transition.
    pub next: usize,
    /// Seconds each slide stays visible.
    pub interval_secs: f32,
    /// Transition duration in seconds.
    pub transition_secs: f32,
    /// Active transition effect.
    pub transition: SlideTransition,
    elapsed: f32,
    /// Progress of active transition (`0.0` = fully current, `1.0` = fully next).
    pub blend: f32,
}

impl SlideshowController {
    /// Creates a slideshow controller with default crossfade transition.
    #[must_use]
    pub fn new(slides: Vec<String>, interval_secs: f32, transition_secs: f32) -> Self {
        let next = usize::from(slides.len() > 1);
        Self {
            slides,
            current: 0,
            next,
            interval_secs: interval_secs.max(2.0),
            transition_secs: transition_secs.clamp(0.1, 10.0),
            transition: SlideTransition::Crossfade,
            elapsed: 0.0,
            blend: 0.0,
        }
    }

    /// Advances slideshow timer and returns active transition blend factor.
    pub fn tick(&mut self, dt_secs: f32) -> f32 {
        if self.slides.len() <= 1 {
            self.blend = 0.0;
            return 0.0;
        }
        self.elapsed += dt_secs.max(0.0);
        if self.elapsed >= self.interval_secs {
            let t = (self.elapsed - self.interval_secs) / self.transition_secs;
            if t >= 1.0 {
                self.current = self.next;
                self.next = (self.current + 1) % self.slides.len();
                self.elapsed = 0.0;
                self.blend = 0.0;
            } else {
                self.blend = t.clamp(0.0, 1.0);
            }
        }
        self.blend
    }
}

/// Blends two equally sized RGB frames using the selected [`SlideTransition`] and `progress`.
#[must_use]
pub fn blend_frames(
    from: &RgbImage,
    to: &RgbImage,
    transition: SlideTransition,
    progress: f32,
) -> RgbImage {
    let p = progress.clamp(0.0, 1.0);
    let (w, h) = from.dimensions();
    let mut out = RgbImage::new(w, h);
    for y in 0..h {
        let uy = y as f32 / h.max(1) as f32;
        for x in 0..w {
            let ux = x as f32 / w.max(1) as f32;
            let t = match transition {
                SlideTransition::Crossfade => p,
                SlideTransition::WipeLeft => ((p - ux) * 14.0 + 0.5).clamp(0.0, 1.0),
                SlideTransition::WipeUp => ((p - (1.0 - uy)) * 14.0 + 0.5).clamp(0.0, 1.0),
                SlideTransition::Radial => {
                    let d = (ux - 0.5).hypot(uy - 0.5) * 1.414;
                    ((p - d) * 12.0 + 0.5).clamp(0.0, 1.0)
                }
            };
            let a = from.get_pixel(x, y);
            let b = to.get_pixel(
                x.min(to.width().saturating_sub(1)),
                y.min(to.height().saturating_sub(1)),
            );
            out.put_pixel(
                x,
                y,
                Rgb([
                    lerp_u8(a[0], b[0], t),
                    lerp_u8(a[1], b[1], t),
                    lerp_u8(a[2], b[2], t),
                ]),
            );
        }
    }
    out
}

/// Displaces an RGB albedo image using a grayscale depth map (`0..=255`) and mouse offset `(ox, oy)`.
#[must_use]
pub fn render_depth_parallax(
    albedo: &RgbImage,
    depth: &RgbImage,
    offset_x: f32,
    offset_y: f32,
    strength_px: f32,
) -> RgbImage {
    let (w, h) = albedo.dimensions();
    let mut out = RgbImage::new(w, h);
    if w == 0 || h == 0 {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let d_px = depth.get_pixel(x.min(depth.width() - 1), y.min(depth.height() - 1));
            let d_norm = f32::from(d_px[0]) / 255.0; // 1.0 = foreground, 0.0 = far bg
            let sx = (x as f32 - offset_x * d_norm * strength_px).clamp(0.0, (w - 1) as f32);
            let sy = (y as f32 - offset_y * d_norm * strength_px).clamp(0.0, (h - 1) as f32);
            out.put_pixel(x, y, sample_bilinear(albedo, sx, sy));
        }
    }
    out
}

fn sample_bilinear(img: &RgbImage, x: f32, y: f32) -> Rgb<u8> {
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(img.width().saturating_sub(1));
    let y1 = (y0 + 1).min(img.height().saturating_sub(1));
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let c00 = img.get_pixel(x0, y0);
    let c10 = img.get_pixel(x1, y0);
    let c01 = img.get_pixel(x0, y1);
    let c11 = img.get_pixel(x1, y1);

    let top_r = lerp_f(f32::from(c00[0]), f32::from(c10[0]), fx);
    let bot_r = lerp_f(f32::from(c01[0]), f32::from(c11[0]), fx);
    let top_g = lerp_f(f32::from(c00[1]), f32::from(c10[1]), fx);
    let bot_g = lerp_f(f32::from(c01[1]), f32::from(c11[1]), fx);
    let top_b = lerp_f(f32::from(c00[2]), f32::from(c10[2]), fx);
    let bot_b = lerp_f(f32::from(c01[2]), f32::from(c11[2]), fx);

    Rgb([
        lerp_f(top_r, bot_r, fy).round().clamp(0.0, 255.0) as u8,
        lerp_f(top_g, bot_g, fy).round().clamp(0.0, 255.0) as u8,
        lerp_f(top_b, bot_b, fy).round().clamp(0.0, 255.0) as u8,
    ])
}

fn lerp_f(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    lerp_f(f32::from(a), f32::from(b), t)
        .round()
        .clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slideshow_parallax_and_video_state_work() {
        assert_eq!(
            detect_video_format(Path::new("loop.MP4")),
            Some(VideoFormat::Mp4)
        );
        assert_eq!(
            detect_video_format(Path::new("clip.webm")),
            Some(VideoFormat::Webm)
        );
        assert_eq!(detect_video_format(Path::new("pic.png")), None);

        let mut vp = VideoPlaybackState {
            source: "loop.mp4".to_string(),
            format: VideoFormat::Mp4,
            position_secs: 8.0,
            duration_secs: 10.0,
            speed: 2.0,
            looping: true,
            muted: true,
            volume: 0.5,
            paused: false,
        };
        vp.tick(2.0);
        assert!((vp.position_secs - 2.0).abs() < 0.001);

        let mut ss = SlideshowController::new(vec!["a.png".into(), "b.png".into()], 5.0, 2.0);
        assert!((ss.tick(6.0) - 0.5).abs() < 0.001);
        ss.tick(1.5);
        assert_eq!(ss.current, 1);

        let a = RgbImage::from_pixel(16, 16, Rgb([0, 0, 0]));
        let b = RgbImage::from_pixel(16, 16, Rgb([200, 100, 50]));
        let mid = blend_frames(&a, &b, SlideTransition::Crossfade, 0.5);
        assert_eq!(mid.get_pixel(8, 8)[0], 100);

        let depth = RgbImage::from_pixel(16, 16, Rgb([255, 255, 255]));
        let p = render_depth_parallax(&b, &depth, 1.0, 0.0, 4.0);
        assert_eq!(p.dimensions(), (16, 16));
    }
}
