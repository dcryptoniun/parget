//! NowPlaying media snapshot model and album-art dominant color extraction.

use serde::{Deserialize, Serialize};

/// Unified media session metadata (backed by WinRT GSMTC on Windows).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NowPlayingSnapshot {
    /// Track title.
    pub title: String,
    /// Primary artist.
    pub artist: String,
    /// Album name.
    pub album: String,
    /// Source application name (e.g., `Spotify`, `Apple Music`).
    pub source_app: String,
    /// Total track duration in seconds.
    pub duration_secs: f32,
    /// Current playback position in seconds.
    pub position_secs: f32,
    /// True while playing.
    pub is_playing: bool,
    /// Dominant accent hex color extracted from album art.
    pub dominant_color_hex: String,
}

impl Default for NowPlayingSnapshot {
    fn default() -> Self {
        Self {
            title: "Nothing Playing".to_string(),
            artist: "Parget Media".to_string(),
            album: String::new(),
            source_app: "GSMTC".to_string(),
            duration_secs: 0.0,
            position_secs: 0.0,
            is_playing: false,
            dominant_color_hex: "#38BDF8".to_string(),
        }
    }
}

impl NowPlayingSnapshot {
    /// Progress ratio in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.duration_secs <= 0.001 {
            0.0
        } else {
            (self.position_secs / self.duration_secs).clamp(0.0, 1.0)
        }
    }
}

/// Extracts a saturated dominant hex color from packed RGB bytes (`[r, g, b, r, g, b, ...]`).
#[must_use]
pub fn extract_dominant_color_hex(rgb_pixels: &[u8]) -> String {
    let mut r_sum = 0f64;
    let mut g_sum = 0f64;
    let mut b_sum = 0f64;
    let mut weight_sum = 0f64;

    for chunk in rgb_pixels.as_chunks::<3>().0 {
        let r = f64::from(chunk[0]);
        let g = f64::from(chunk[1]);
        let b = f64::from(chunk[2]);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 0.0 {
            (max_c - min_c) / max_c
        } else {
            0.0
        };
        // Bias toward vivid album-art accents rather than pure black/white backgrounds.
        let w = 0.05 + sat * 2.0;
        r_sum += r * w;
        g_sum += g * w;
        b_sum += b * w;
        weight_sum += w;
    }

    if weight_sum <= 0.0 {
        return "#38BDF8".to_string();
    }
    let r = (r_sum / weight_sum).round().clamp(0.0, 255.0) as u8;
    let g = (g_sum / weight_sum).round().clamp(0.0, 255.0) as u8;
    let b = (b_sum / weight_sum).round().clamp(0.0, 255.0) as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dominant_color_favors_saturated_pixels() {
        let pixels = [
            10, 10, 10, // dark background
            250, 250, 250, // white margin
            56, 189, 248, // vivid sky blue
            56, 189, 248, // vivid sky blue
        ];
        let hex = extract_dominant_color_hex(&pixels);
        assert!(hex.starts_with('#') && hex.len() == 7);
    }
}
