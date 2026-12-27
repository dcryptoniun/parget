//! Pure-Rust procedural time-of-day painted scenes with foreground occlusion masks,
//! depth-occluded clock rendering, photo calm-spot placement, palette extraction,
//! and bounded disk caching.

use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Visual style for the desktop clock composited inside a scene or wallpaper.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum DepthClockStyle {
    /// Clean lightweight sans-style geometric clock.
    #[default]
    Minimal,
    /// Tall high-impact editorial display numerals ideal behind mountain peaks and towers.
    EditorialTall,
    /// Frosted pill badge suited to busy photographs.
    GlassPill,
}

impl DepthClockStyle {
    /// Human-readable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Minimal => "Minimal",
            Self::EditorialTall => "Editorial Tall",
            Self::GlassPill => "Glass Pill",
        }
    }
}

/// Extracted harmonious color palette used to tint Parget's shell surfaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedPalette {
    /// Primary vibrant accent hex (`#RRGGBB`).
    pub accent_hex: String,
    /// Secondary complementary accent hex (`#RRGGBB`).
    pub accent_secondary_hex: String,
    /// Suggested dark translucent surface base hex (`#RRGGBB`).
    pub surface_dark_hex: String,
    /// Suggested light translucent surface base hex (`#RRGGBB`).
    pub surface_light_hex: String,
    /// High-contrast readable ink hex (`#RRGGBB`) for text over dominant region.
    pub ink_hex: String,
    /// True when the scene/photo reads predominantly dark.
    pub is_dark: bool,
}

/// Candidate calm location on an arbitrary photograph where a clock stays legible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockPlacement {
    /// Top-left calm zone.
    TopLeft,
    /// Top-center calm zone.
    TopCenter,
    /// Top-right calm zone.
    TopRight,
    /// Centered hero zone.
    Center,
    /// Bottom-left calm zone.
    BottomLeft,
    /// Bottom-right calm zone.
    BottomRight,
}

/// Result of analyzing a photograph for the calmest, highest-contrast clock spot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalmSpotResult {
    /// Recommended placement anchor.
    pub placement: ClockPlacement,
    /// Normalized anchor center `(x, y)` in `0.0..=1.0`.
    pub center: (f32, f32),
    /// Recommended foreground ink hex (`#F8FAFC` or `#0F172A`).
    pub ink_hex: String,
    /// Relative calm score (lower visual edge variance is better).
    pub edge_energy: f32,
}

/// Metadata descriptor for a built-in procedural painted scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneDescriptor {
    /// Stable slug ID (e.g., `alpine-ridge`).
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Short poetic subtitle.
    pub subtitle: &'static str,
    /// Recommended clock Y height (`0.0..=1.0`, tucked behind the foreground silhouette).
    pub clock_y_permille: u16,
}

/// All 12 original GerStudio procedural depth-layered painted scenes.
pub const BUILTIN_SCENES: &[SceneDescriptor] = &[
    SceneDescriptor {
        id: "alpine-ridge",
        name: "Alpine Ridge",
        subtitle: "Layered snow peaks and misty valleys illuminated across the day",
        clock_y_permille: 480,
    },
    SceneDescriptor {
        id: "harbor-lighthouse",
        name: "Harbor Lighthouse",
        subtitle: "Calm horizon sea, coastal headland, and rotating night beacon",
        clock_y_permille: 440,
    },
    SceneDescriptor {
        id: "obsidian-towers",
        name: "Obsidian Towers",
        subtitle: "Architectural skyline monoliths with warm dusk window glow",
        clock_y_permille: 470,
    },
    SceneDescriptor {
        id: "desert-dunes",
        name: "Desert Dunes",
        subtitle: "Wind-carved ochre ridges sweeping across crisp sunlight",
        clock_y_permille: 500,
    },
    SceneDescriptor {
        id: "sakura-valley",
        name: "Sakura Valley",
        subtitle: "Soft pink-lit hillside fog transitioning to indigo twilight",
        clock_y_permille: 470,
    },
    SceneDescriptor {
        id: "fjord-mirror",
        name: "Fjord Mirror",
        subtitle: "Steep granite walls mirrored across still glacial water",
        clock_y_permille: 440,
    },
    SceneDescriptor {
        id: "canyon-dusk",
        name: "Canyon Dusk",
        subtitle: "Stepped sandstone mesas bathed in deep golden-hour haze",
        clock_y_permille: 480,
    },
    SceneDescriptor {
        id: "coastal-cliffs",
        name: "Coastal Cliffs",
        subtitle: "Dramatic sea cliffs overlooking reflective rolling tide",
        clock_y_permille: 460,
    },
    SceneDescriptor {
        id: "pine-silhouette",
        name: "Pine Silhouette",
        subtitle: "Evergreen timberline framing a calm alpine dawn lake",
        clock_y_permille: 475,
    },
    SceneDescriptor {
        id: "cloud-sea",
        name: "Cloud Sea",
        subtitle: "Sunlit summit islands floating above soft rolling clouds",
        clock_y_permille: 475,
    },
    SceneDescriptor {
        id: "pagoda-mist",
        name: "Pagoda Mist",
        subtitle: "Tiered ridge pavilion emerging from pale mountain mist",
        clock_y_permille: 430,
    },
    SceneDescriptor {
        id: "aurora-tundra",
        name: "Aurora Tundra",
        subtitle: "Arctic glacial range beneath shimmering dusk-to-night ribbons",
        clock_y_permille: 470,
    },
];

/// Looks up a built-in scene descriptor by ID.
#[must_use]
pub fn find_scene(id: &str) -> Option<&'static SceneDescriptor> {
    BUILTIN_SCENES
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(id))
}

/// Rendered scene output containing the painted RGB frame and foreground occlusion mask.
///
/// Pixels with `foreground_mask[y * width + x] > 127` belong to foreground structures
/// (mountains, towers, cliffs, pines) that naturally occlude a depth-layered clock.
#[derive(Debug, Clone)]
pub struct RenderedScene {
    /// Painted RGB frame.
    pub image: RgbImage,
    /// Grayscale foreground mask (`0` = sky/background, `255` = foreground silhouette).
    pub foreground_mask: Vec<u8>,
}

/// Quantizes time-of-day into 10-minute buckets (matches gentle atmospheric repaint cadence).
#[must_use]
pub fn quantize_10min_bucket(hour: f32) -> u16 {
    let wrapped = hour.rem_euclid(24.0);
    ((wrapped * 6.0).floor() as u16).min(143)
}

/// Renders a procedural time-of-day painted scene and its foreground occlusion mask.
#[must_use]
pub fn render_scene(scene_id: &str, width: u32, height: u32, hour: f32) -> RenderedScene {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
    let t = hour.rem_euclid(24.0);
    let day = solar_elevation(t);
    let night = (1.0 - smoothstep(-0.18, 0.22, day)).clamp(0.0, 1.0);
    let golden = (1.0 - ((day - 0.08).abs() / 0.28)).clamp(0.0, 1.0);
    let (sky_top, sky_mid, sky_bot, sun_col) = sky_palette(scene_id, day, golden, night);

    let sun_x = ((t - 5.0) / 14.0).clamp(-0.2, 1.2);
    let sun_y = 0.62 - day * 0.46;
    let aspect = w as f32 / h as f32;

    let mut image = RgbImage::new(w, h);
    let mut mask = vec![0u8; (w as usize) * (h as usize)];

    for y in 0..h {
        let v = y as f32 / (h.saturating_sub(1).max(1)) as f32;
        let grad_base = if v < 0.52 {
            lerp_rgb(sky_top, sky_mid, v / 0.52)
        } else {
            lerp_rgb(sky_mid, sky_bot, (v - 0.52) / 0.48)
        };

        for x in 0..w {
            let u = x as f32 / (w.saturating_sub(1).max(1)) as f32;
            let mut col = grad_base;

            // Sun / Moon disc and soft atmospheric halo (rolled off cleanly to avoid whiteout)
            let dx = (u - sun_x) * aspect;
            let dy = v - sun_y;
            let dist = dx.hypot(dy);
            let halo = (-dist * 4.2).exp() * (0.14 + 0.14 * golden + 0.08 * day.max(0.0));
            let disc = smoothstep(0.044, 0.028, dist) * (0.58 * smoothstep(-0.12, 0.08, day));
            col = lerp_rgb(col, sun_col, (halo + disc).clamp(0.0, 0.82));

            // Stars during twilight & night
            if night > 0.15 && v < 0.68 {
                let star = hash21(x / 2, y / 2);
                if star > 0.992 {
                    let twinkle = 0.55 + 0.45 * ((t * 1.7 + star * 90.0).sin());
                    let fade = (1.0 - v / 0.68).clamp(0.0, 1.0);
                    col = add_rgb(col, scale_rgb([0.92, 0.95, 1.0], night * fade * twinkle));
                }
            }

            // Aurora ribbon accent on tundra scene
            if scene_id == "aurora-tundra" && v < 0.60 {
                let wv = (u * 5.2 + t * 0.18).sin() * 0.09 + (u * 11.0 - t * 0.11).cos() * 0.03;
                let band = (-((v - (0.28 + wv)).abs() * 11.0)).exp();
                let aurora_col = lerp_rgb([0.16, 0.92, 0.72], [0.46, 0.44, 0.98], u);
                col = add_rgb(col, scale_rgb(aurora_col, band * (0.22 + 0.55 * night)));
            }

            // Cloud sea floating strata
            if scene_id == "cloud-sea" && v > 0.52 {
                let cwave = ((u * 7.0 + t * 0.05).sin() * 0.035) + ((u * 13.0).cos() * 0.015);
                let mist = smoothstep(0.56 + cwave, 0.90, v);
                col = lerp_rgb(
                    col,
                    lerp_rgb(sky_bot, [0.95, 0.96, 0.99], day.max(0.0) * 0.5),
                    mist * 0.7,
                );
            }

            // Soft horizon atmospheric mist
            let haze = (-((v - 0.56).abs() * 7.5)).exp() * (0.14 + 0.16 * golden);
            col = lerp_rgb(col, sky_bot, haze);

            // Far & mid mountain/ridge layers (not occluding clock yet)
            let far_h = silhouette_height(scene_id, u, 0);
            if v >= far_h {
                let depth_t = ((v - far_h) / (1.0 - far_h).max(0.05)).clamp(0.0, 1.0);
                let far_col = tint_layer(scene_id, sky_bot, day, golden, night, 0);
                col = lerp_rgb(
                    add_rgb(
                        far_col,
                        scale_rgb(sun_col, (1.0 - depth_t) * 0.09 * (0.5 + golden)),
                    ),
                    scale_rgb(far_col, 0.78),
                    depth_t,
                );
            }

            let mid_h = silhouette_height(scene_id, u, 1);
            if v >= mid_h {
                let depth_t = ((v - mid_h) / (1.0 - mid_h).max(0.05)).clamp(0.0, 1.0);
                let mid_col = tint_layer(scene_id, sky_bot, day, golden, night, 1);
                col = lerp_rgb(mid_col, scale_rgb(mid_col, 0.68), depth_t);
            }

            // Near foreground silhouette (occludes the depth-layered desktop clock!)
            let fg_h = silhouette_height(scene_id, u, 2);
            let mut is_fg = v >= fg_h;
            let mut fg_col = tint_layer(scene_id, sky_bot, day, golden, night, 2);

            // Special architectural accents per scene
            if scene_id == "obsidian-towers" && is_fg && night > 0.25 {
                let wx = ((u * 80.0).fract() - 0.5).abs();
                let wy = ((v * 56.0).fract() - 0.5).abs();
                let lit = hash21((u * 80.0) as u32, (v * 56.0) as u32);
                if wx < 0.24 && wy < 0.20 && lit > 0.74 {
                    fg_col = lerp_rgb(fg_col, [0.99, 0.80, 0.44], night * 0.85);
                }
            } else if scene_id == "harbor-lighthouse" {
                let tower_cx = 0.74;
                let in_tower = (u - tower_cx).abs() < 0.015 && v > 0.50 && v < 0.72;
                let in_lantern = (u - tower_cx).abs() < 0.020 && v > 0.48 && v <= 0.505;
                if in_tower {
                    is_fg = true;
                    fg_col = lerp_rgb([0.16, 0.19, 0.26], [0.85, 0.86, 0.90], day.max(0.0) * 0.6);
                } else if in_lantern {
                    is_fg = true;
                    fg_col = [1.0, 0.91, 0.62];
                } else if night > 0.2 {
                    let bdx = u - tower_cx;
                    let bdy = v - 0.492;
                    if bdx < 0.0 && (bdy - bdx * 0.12).abs() < (0.012 + (-bdx) * 0.08) {
                        col = add_rgb(
                            col,
                            scale_rgb([1.0, 0.92, 0.64], night * 0.22 * (1.0 + bdx).max(0.0)),
                        );
                    }
                }
            } else if scene_id == "pagoda-mist" {
                let pcx = 0.50;
                let p_roof1 = (u - pcx).abs() < 0.055 && v > 0.54 && v < 0.56;
                let p_roof2 = (u - pcx).abs() < 0.042 && v > 0.49 && v < 0.51;
                let p_roof3 = (u - pcx).abs() < 0.028 && v > 0.44 && v < 0.46;
                let p_body = (u - pcx).abs() < 0.020 && (0.46..0.64).contains(&v);
                if p_roof1 || p_roof2 || p_roof3 || p_body {
                    is_fg = true;
                    fg_col = scale_rgb(fg_col, 0.72);
                }
            }

            if is_fg {
                let depth_t = ((v - fg_h) / (1.0 - fg_h).max(0.05)).clamp(0.0, 1.0);
                let rim = ((0.018 - (v - fg_h).abs()) / 0.018).clamp(0.0, 1.0)
                    * (0.14 + 0.22 * golden + 0.10 * day.max(0.0));
                col = add_rgb(
                    lerp_rgb(fg_col, scale_rgb(fg_col, 0.58), depth_t),
                    scale_rgb(sun_col, rim),
                );
                mask[(y * w + x) as usize] = 255;
            }

            // Glassy water reflection for fjord / harbor / coastal / pine scenes
            if matches!(
                scene_id,
                "fjord-mirror" | "harbor-lighthouse" | "coastal-cliffs" | "pine-silhouette"
            ) && v > 0.74
            {
                let ripple = (u * 46.0 + v * 90.0 + t * 1.4).sin() * 0.014;
                let ref_col = lerp_rgb(sky_bot, sky_mid, ((v - 0.74) / 0.26).clamp(0.0, 1.0));
                let glint = (-((u - sun_x).abs() * 14.0)).exp() * (0.26 + 0.22 * golden);
                col = add_rgb(
                    lerp_rgb(col, scale_rgb(ref_col, 0.62), 0.74),
                    scale_rgb(sun_col, glint + ripple.max(0.0)),
                );
                mask[(y * w + x) as usize] = 0;
            }

            // Gentle anti-banding grain
            let dither = (hash21(x, y) - 0.5) * 0.012;
            image.put_pixel(
                x,
                y,
                Rgb([
                    ((col[0] + dither).clamp(0.0, 1.0) * 255.0).round() as u8,
                    ((col[1] + dither).clamp(0.0, 1.0) * 255.0).round() as u8,
                    ((col[2] + dither).clamp(0.0, 1.0) * 255.0).round() as u8,
                ]),
            );
        }
    }

    RenderedScene {
        image,
        foreground_mask: mask,
    }
}

/// Composites a crisp vector-grid desktop clock into a rendered scene,
/// tucking it behind the foreground silhouette mask when `depth_occluded` is `true`.
#[must_use]
pub fn render_depth_clock(
    scene: &RenderedScene,
    time_text: &str,
    date_text: Option<&str>,
    style: DepthClockStyle,
    depth_occluded: bool,
    y_norm: f32,
    opacity: f32,
) -> RgbImage {
    let mut out = scene.image.clone();
    let (w, h) = out.dimensions();
    let alpha_base = opacity.clamp(0.15, 1.0);
    let cy = (y_norm.clamp(0.12, 0.80) * h as f32).round() as i32;
    let cx = (w as f32 * 0.5).round() as i32;

    let (glyph_w, glyph_h, gap, thick) = match style {
        DepthClockStyle::EditorialTall => {
            let gh = (h as f32 * 0.30).round().max(24.0) as i32;
            let gw = (gh as f32 * 0.44).round().max(10.0) as i32;
            (gw, gh, (gw / 4).max(3), (gw / 5).max(2))
        }
        DepthClockStyle::Minimal => {
            let gh = (h as f32 * 0.19).round().max(18.0) as i32;
            let gw = (gh as f32 * 0.52).round().max(9.0) as i32;
            (gw, gh, (gw / 3).max(3), (gw / 7).max(2))
        }
        DepthClockStyle::GlassPill => {
            let gh = (h as f32 * 0.15).round().max(16.0) as i32;
            let gw = (gh as f32 * 0.54).round().max(8.0) as i32;
            (gw, gh, (gw / 3).max(2), (gw / 6).max(2))
        }
    };

    let chars: Vec<char> = time_text.chars().collect();
    let total_w: i32 = chars
        .iter()
        .map(|&c| if c == ':' { glyph_w / 2 } else { glyph_w } + gap)
        .sum::<i32>()
        - gap;

    // Pick crisp light/dark ink by sampling mean sky luminance behind clock bounds
    let bg_luma = sample_region_luma(
        &out,
        (cx - total_w / 2).max(0) as u32,
        (cy - glyph_h / 2).max(0) as u32,
        total_w.max(1) as u32,
        glyph_h.max(1) as u32,
    );
    let ink = if bg_luma > 0.62 {
        [18u8, 26, 42]
    } else {
        [246u8, 249, 255]
    };

    if style == DepthClockStyle::GlassPill {
        let pad_x = (glyph_w / 2).max(10);
        let pad_y = (glyph_h / 3).max(8);
        let pill_bg = if bg_luma > 0.62 {
            [248u8, 250, 252]
        } else {
            [15u8, 23, 42]
        };
        blend_rect(
            &mut out,
            cx - total_w / 2 - pad_x,
            cy - glyph_h / 2 - pad_y,
            cx + total_w / 2 + pad_x,
            cy + glyph_h / 2 + pad_y,
            pill_bg,
            0.38 * alpha_base,
            if depth_occluded {
                Some(&scene.foreground_mask)
            } else {
                None
            },
        );
    }

    let mut cur_x = cx - total_w / 2;
    let top_y = cy - glyph_h / 2;
    let occlude_mask = if depth_occluded {
        Some(scene.foreground_mask.as_slice())
    } else {
        None
    };

    for ch in chars {
        if ch == ':' {
            let cw = glyph_w / 2;
            let dot_sz = thick.max(2);
            blend_rect(
                &mut out,
                cur_x + (cw - dot_sz) / 2,
                top_y + glyph_h / 3 - dot_sz / 2,
                cur_x + (cw + dot_sz) / 2,
                top_y + glyph_h / 3 + dot_sz / 2,
                ink,
                alpha_base,
                occlude_mask,
            );
            blend_rect(
                &mut out,
                cur_x + (cw - dot_sz) / 2,
                top_y + (glyph_h * 2) / 3 - dot_sz / 2,
                cur_x + (cw + dot_sz) / 2,
                top_y + (glyph_h * 2) / 3 + dot_sz / 2,
                ink,
                alpha_base,
                occlude_mask,
            );
            cur_x += cw + gap;
        } else {
            draw_seven_seg(
                &mut out,
                ch,
                cur_x,
                top_y,
                glyph_w,
                glyph_h,
                thick,
                ink,
                alpha_base,
                occlude_mask,
            );
            cur_x += glyph_w + gap;
        }
    }

    // Subtle date hairline indicator below main clock when enabled
    if let Some(date) = date_text
        && !date.trim().is_empty()
    {
        let bar_w = (total_w / 3).max(24);
        let bar_y = top_y + glyph_h + (glyph_h / 10).max(4);
        blend_rect(
            &mut out,
            cx - bar_w / 2,
            bar_y,
            cx + bar_w / 2,
            bar_y + 2,
            ink,
            alpha_base * 0.65,
            occlude_mask,
        );
    }

    out
}

/// Analyzes an arbitrary photograph and returns the calmest, highest-contrast clock placement.
#[must_use]
pub fn find_calm_clock_spot(img: &RgbImage) -> CalmSpotResult {
    let candidates = [
        (ClockPlacement::TopLeft, (0.20, 0.22)),
        (ClockPlacement::TopCenter, (0.50, 0.22)),
        (ClockPlacement::TopRight, (0.80, 0.22)),
        (ClockPlacement::Center, (0.50, 0.44)),
        (ClockPlacement::BottomLeft, (0.22, 0.76)),
        (ClockPlacement::BottomRight, (0.78, 0.76)),
    ];
    let (w, h) = img.dimensions();
    let rw = (w / 4).max(16);
    let rh = (h / 5).max(12);

    let mut best = CalmSpotResult {
        placement: ClockPlacement::TopCenter,
        center: (0.50, 0.22),
        ink_hex: "#F8FAFC".to_string(),
        edge_energy: f32::MAX,
    };

    for (placement, (cx, cy)) in candidates {
        let x0 = ((cx * w as f32) as u32)
            .saturating_sub(rw / 2)
            .min(w.saturating_sub(rw));
        let y0 = ((cy * h as f32) as u32)
            .saturating_sub(rh / 2)
            .min(h.saturating_sub(rh));
        let mut energy = 0.0_f64;
        let mut luma_sum = 0.0_f64;
        let mut count = 0u64;
        for y in y0..(y0 + rh).min(h.saturating_sub(1)) {
            for x in x0..(x0 + rw).min(w.saturating_sub(1)) {
                let p = img.get_pixel(x, y);
                let pr = img.get_pixel(x + 1, y);
                let pd = img.get_pixel(x, y + 1);
                let l = pixel_luma(p);
                let gx = (pixel_luma(pr) - l).abs();
                let gy = (pixel_luma(pd) - l).abs();
                energy += f64::from(gx + gy);
                luma_sum += f64::from(l);
                count += 1;
            }
        }
        let avg_energy = if count > 0 {
            (energy / count as f64) as f32
        } else {
            1.0
        };
        let avg_luma = if count > 0 {
            (luma_sum / count as f64) as f32
        } else {
            0.2
        };
        // Slight preference for top zones when edge energy is very close.
        let bias = if matches!(
            placement,
            ClockPlacement::TopCenter | ClockPlacement::TopLeft
        ) {
            0.96
        } else {
            1.0
        };
        let score = avg_energy * bias;
        if score < best.edge_energy {
            best = CalmSpotResult {
                placement,
                center: (cx, cy),
                ink_hex: if avg_luma > 0.58 {
                    "#0F172A".to_string()
                } else {
                    "#F8FAFC".to_string()
                },
                edge_energy: score,
            };
        }
    }
    best
}

/// Extracts a harmonious UI color palette from any RGB frame or painted scene.
#[must_use]
pub fn extract_palette_from_image(img: &RgbImage) -> ExtractedPalette {
    let (w, h) = img.dimensions();
    let step_x = (w / 48).max(1);
    let step_y = (h / 32).max(1);

    let mut bins: HashMap<u16, (u64, u64, u64, u64)> = HashMap::new();
    let mut luma_total = 0.0_f64;
    let mut pixels = 0u64;

    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let p = img.get_pixel(x, y);
            luma_total += f64::from(pixel_luma(p));
            pixels += 1;
            // Quantize to 4-bit-per-channel RGB buckets for fast dominant color clustering.
            let key =
                (u16::from(p[0] >> 4) << 8) | (u16::from(p[1] >> 4) << 4) | u16::from(p[2] >> 4);
            let entry = bins.entry(key).or_insert((0, 0, 0, 0));
            entry.0 += 1;
            entry.1 += u64::from(p[0]);
            entry.2 += u64::from(p[1]);
            entry.3 += u64::from(p[2]);
            x += step_x;
        }
        y += step_y;
    }

    let mut ranked: Vec<(f32, [u8; 3])> = bins
        .into_values()
        .filter(|(c, _, _, _)| *c > 0)
        .map(|(c, r, g, b)| {
            let rgb = [(r / c) as u8, (g / c) as u8, (b / c) as u8];
            let max_c = rgb[0].max(rgb[1]).max(rgb[2]) as f32 / 255.0;
            let min_c = rgb[0].min(rgb[1]).min(rgb[2]) as f32 / 255.0;
            let sat = if max_c > 0.01 {
                (max_c - min_c) / max_c
            } else {
                0.0
            };
            // Prefer moderately saturated colors with real presence as UI accent.
            let score = (c as f32).sqrt() * (0.35 + sat * 1.9);
            (score, rgb)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));

    let primary = ranked.first().map_or([56, 189, 248], |v| v.1);
    let secondary = ranked
        .iter()
        .skip(1)
        .find(|(_, c)| color_dist(primary, *c) > 48.0)
        .map_or([129, 140, 248], |v| v.1);

    // Ensure accent stays vibrant enough on dark glass.
    let accent = boost_vibrance(primary);
    let accent2 = boost_vibrance(secondary);

    let avg_luma = if pixels > 0 {
        (luma_total / pixels as f64) as f32
    } else {
        0.15
    };
    let is_dark = avg_luma < 0.56;

    // Derive tinted dark & light surface bases gently echoing dominant hue.
    let surface_dark = [
        (10 + u16::from(primary[0]) / 18).min(28) as u8,
        (14 + u16::from(primary[1]) / 18).min(32) as u8,
        (22 + u16::from(primary[2]) / 16).min(44) as u8,
    ];
    let surface_light = [
        (232 + u16::from(primary[0]) / 24).min(252) as u8,
        (236 + u16::from(primary[1]) / 24).min(253) as u8,
        (242 + u16::from(primary[2]) / 24).min(255) as u8,
    ];

    ExtractedPalette {
        accent_hex: rgb_hex(accent),
        accent_secondary_hex: rgb_hex(accent2),
        surface_dark_hex: rgb_hex(surface_dark),
        surface_light_hex: rgb_hex(surface_light),
        ink_hex: if is_dark {
            "#F1F5F9".to_string()
        } else {
            "#0F172A".to_string()
        },
        is_dark,
    }
}

/// Bounded on-disk PNG cache for rendered procedural scenes (keeps idle RAM near zero).
#[derive(Debug, Clone)]
pub struct SceneDiskCache {
    /// Directory storing cached PNG frames.
    pub dir: PathBuf,
    /// Maximum cached PNGs retained before pruning oldest entries.
    pub max_entries: usize,
}

impl SceneDiskCache {
    /// Creates a cache handle rooted at `dir`.
    #[must_use]
    pub fn new(dir: PathBuf, max_entries: usize) -> Self {
        Self {
            dir,
            max_entries: max_entries.clamp(4, 200),
        }
    }

    /// Computes a deterministic cache filename for a scene render.
    #[must_use]
    pub fn cache_path(&self, scene_id: &str, width: u32, height: u32, hour: f32) -> PathBuf {
        let bucket = quantize_10min_bucket(hour);
        let safe_id: String = scene_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        self.dir
            .join(format!("{safe_id}_{width}x{height}_b{bucket:03}.png"))
    }

    /// Saves a rendered PNG to cache and prunes oldest entries exceeding `max_entries`.
    pub fn store(
        &self,
        scene_id: &str,
        width: u32,
        height: u32,
        hour: f32,
        img: &RgbImage,
    ) -> Result<PathBuf, image::ImageError> {
        let _ = fs::create_dir_all(&self.dir);
        let path = self.cache_path(scene_id, width, height, hour);
        img.save(&path)?;
        self.prune();
        Ok(path)
    }

    /// Removes oldest PNG files when cache grows past `max_entries`.
    pub fn prune(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) != Some("png") {
                    return None;
                }
                let modified = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                Some((modified, p))
            })
            .collect();
        if files.len() <= self.max_entries {
            return;
        }
        files.sort_by_key(|(t, _)| *t);
        let excess = files.len() - self.max_entries;
        for (_, p) in files.into_iter().take(excess) {
            let _ = fs::remove_file(p);
        }
    }
}

/// Default cache location inside the user's Parget data directory.
#[must_use]
pub fn default_scene_cache_dir() -> PathBuf {
    parget_core::PargetConfig::default_data_dir().join("scene_cache")
}

/// Convenience helper: render a scene into a PNG file inside `cache` (or reuse cached copy).
pub fn render_scene_cached(
    cache: &SceneDiskCache,
    scene_id: &str,
    width: u32,
    height: u32,
    hour: f32,
) -> Result<(PathBuf, RenderedScene), image::ImageError> {
    let scene = render_scene(scene_id, width, height, hour);
    let path = cache.cache_path(scene_id, width, height, hour);
    if !path.exists() {
        let _ = cache.store(scene_id, width, height, hour, &scene.image)?;
    }
    Ok((path, scene))
}

/// Computes normalized solar elevation `-1.0..=1.0` peaking around `12:30`.
fn solar_elevation(hour: f32) -> f32 {
    (((hour - 6.5) / 24.0) * std::f32::consts::TAU).sin()
}

fn sky_palette(
    scene_id: &str,
    day: f32,
    golden: f32,
    night: f32,
) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    let day_t = smoothstep(-0.15, 0.55, day);
    let mut top = lerp_rgb([0.03, 0.05, 0.13], [0.12, 0.34, 0.68], day_t);
    let mut mid = lerp_rgb([0.07, 0.10, 0.21], [0.34, 0.56, 0.82], day_t);
    let mut bot = lerp_rgb([0.11, 0.15, 0.26], [0.68, 0.78, 0.88], day_t);
    let mut sun = lerp_rgb([0.82, 0.88, 1.0], [1.0, 0.90, 0.72], day_t);

    // Rich amber-peach-violet golden hour glow
    top = lerp_rgb(top, [0.16, 0.14, 0.34], golden * 0.72);
    mid = lerp_rgb(mid, [0.62, 0.30, 0.38], golden * 0.70);
    bot = lerp_rgb(bot, [0.92, 0.56, 0.34], golden * 0.78);
    sun = lerp_rgb(sun, [1.0, 0.68, 0.38], golden * 0.80);

    // Subtle per-scene art direction
    match scene_id {
        "sakura-valley" => {
            mid = lerp_rgb(mid, [0.90, 0.68, 0.78], 0.34 * (1.0 - night * 0.6));
            bot = lerp_rgb(bot, [0.96, 0.80, 0.86], 0.32 * (1.0 - night * 0.6));
        }
        "desert-dunes" | "canyon-dusk" => {
            mid = lerp_rgb(mid, [0.88, 0.60, 0.42], 0.30 * (1.0 - night * 0.6));
            bot = lerp_rgb(bot, [0.94, 0.72, 0.48], 0.38 * (1.0 - night * 0.6));
        }
        "obsidian-towers" => {
            top = lerp_rgb(top, [0.07, 0.09, 0.16], 0.28);
            sun = lerp_rgb(sun, [0.56, 0.78, 0.98], 0.20);
        }
        "aurora-tundra" => {
            top = lerp_rgb(top, [0.03, 0.08, 0.14], 0.40);
            mid = lerp_rgb(mid, [0.08, 0.24, 0.30], 0.30);
        }
        _ => {}
    }

    (top, mid, bot, sun)
}

fn silhouette_height(scene_id: &str, u: f32, layer: u8) -> f32 {
    let base = match layer {
        0 => 0.56,
        1 => 0.65,
        _ => 0.73,
    };
    let shift = f32::from(layer) * 1.9;
    match scene_id {
        "obsidian-towers" => {
            let cols = match layer {
                0 => 14.0,
                1 => 11.0,
                _ => 8.0,
            };
            let cell = (u * cols + shift).floor() as u32;
            let h_var = hash21(cell, u32::from(layer) * 31 + 7);
            base - h_var
                * match layer {
                    0 => 0.16,
                    1 => 0.20,
                    _ => 0.26,
                }
        }
        "desert-dunes" => {
            base - ((u * 4.2 + shift).sin() * 0.075 + (u * 8.1 - shift).cos() * 0.025)
                .clamp(-0.04, 0.12)
        }
        "canyon-dusk" => {
            let raw = (u * 6.5 + shift).sin() * 0.5 + 0.5;
            let stepped = (raw * 3.0).floor() / 3.0;
            base - stepped * 0.18
        }
        "harbor-lighthouse" => {
            if layer == 2 {
                let headland = smoothstep(0.55, 0.85, u) * 0.10;
                0.76 - headland
            } else {
                base - (u * 3.5 + shift).sin().abs() * 0.08
            }
        }
        "fjord-mirror" => {
            let left_wall = (1.0 - smoothstep(0.18, 0.44, u)) * 0.26;
            let right_wall = smoothstep(0.56, 0.84, u) * 0.24;
            let crag = (u * 18.0 + shift).sin().abs() * 0.03;
            (base + 0.04) - (left_wall + right_wall + crag) * (0.65 + f32::from(layer) * 0.18)
        }
        "pine-silhouette" => {
            let ridge = (u * 5.0 + shift).sin().abs() * 0.10;
            let needles = if layer == 2 {
                ((u * 90.0).sin().abs() * 0.035) * ((u * 23.0).cos().abs())
            } else {
                0.0
            };
            base - ridge - needles
        }
        _ => {
            let p1 = (u * (4.2 + f32::from(layer)) + shift).sin().abs() * 0.13;
            let p2 = (u * 11.3 - shift).cos().abs() * 0.055;
            let p3 = (u * 21.7 + shift * 2.0).sin().abs() * 0.022;
            base - (p1 + p2 + p3) * (0.85 + f32::from(layer) * 0.09)
        }
    }
}

fn tint_layer(
    scene_id: &str,
    sky_bot: [f32; 3],
    day: f32,
    golden: f32,
    night: f32,
    layer: u8,
) -> [f32; 3] {
    let dark = match scene_id {
        "desert-dunes" | "canyon-dusk" => [0.22, 0.12, 0.09],
        "sakura-valley" => [0.16, 0.10, 0.18],
        "pine-silhouette" => [0.06, 0.12, 0.11],
        "aurora-tundra" => [0.05, 0.09, 0.14],
        _ => [0.06, 0.09, 0.15],
    };
    let factor = match layer {
        0 => 0.56 - night * 0.12,
        1 => 0.34 - night * 0.08,
        _ => 0.10 + golden * 0.05,
    }
    .clamp(0.05, 0.72);
    let mix = lerp_rgb(dark, sky_bot, factor);
    lerp_rgb(mix, scale_rgb(mix, 0.65), (1.0 - day.max(0.0)) * 0.35)
}

#[allow(clippy::too_many_arguments)]
fn draw_seven_seg(
    img: &mut RgbImage,
    ch: char,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    t: i32,
    color: [u8; 3],
    alpha: f32,
    mask: Option<&[u8]>,
) {
    // Bit layout: a(top) b(tr) c(br) d(bot) e(bl) f(tl) g(mid)
    let bits: u8 = match ch {
        '0' => 0b0011_1111,
        '1' => 0b0000_0110,
        '2' => 0b0101_1011,
        '3' => 0b0100_1111,
        '4' => 0b0110_0110,
        '5' => 0b0110_1101,
        '6' => 0b0111_1101,
        '7' => 0b0000_0111,
        '8' => 0b0111_1111,
        '9' => 0b0110_1111,
        '-' => 0b0100_0000,
        _ => 0,
    };
    let mid_y = y + (h - t) / 2;
    let seg_a = bits & 0b0000_0001 != 0;
    let seg_b = bits & 0b0000_0010 != 0;
    let seg_c = bits & 0b0000_0100 != 0;
    let seg_d = bits & 0b0000_1000 != 0;
    let seg_e = bits & 0b0001_0000 != 0;
    let seg_f = bits & 0b0010_0000 != 0;
    let seg_g = bits & 0b0100_0000 != 0;

    let (img_w, img_h) = img.dimensions();
    let sx = x.max(0) as u32;
    let sy = y.max(0) as u32;
    let ex = ((x + w).max(0) as u32).min(img_w);
    let ey = ((y + h).max(0) as u32).min(img_h);
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;

    for py in sy..ey {
        let ly = py as i32;
        let in_top = seg_a && ly < y + t;
        let in_mid = seg_g && ly >= mid_y && ly < mid_y + t;
        let in_bot = seg_d && ly >= y + h - t;
        let in_upper = ly < mid_y + t;
        let in_lower = ly >= mid_y;
        for px in sx..ex {
            let lx = px as i32;
            let in_left = (seg_f && in_upper || seg_e && in_lower) && lx < x + t;
            let in_right = (seg_b && in_upper || seg_c && in_lower) && lx >= x + w - t;
            if !(in_top || in_mid || in_bot || in_left || in_right) {
                continue;
            }
            if let Some(m) = mask
                && m[(py * img_w + px) as usize] > 127
            {
                continue;
            }
            let p = img.get_pixel_mut(px, py);
            p[0] = (f32::from(p[0]) * inv + f32::from(color[0]) * a).round() as u8;
            p[1] = (f32::from(p[1]) * inv + f32::from(color[1]) * a).round() as u8;
            p[2] = (f32::from(p[2]) * inv + f32::from(color[2]) * a).round() as u8;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn blend_rect(
    img: &mut RgbImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    color: [u8; 3],
    alpha: f32,
    mask: Option<&[u8]>,
) {
    let (w, h) = img.dimensions();
    let sx = x0.max(0) as u32;
    let sy = y0.max(0) as u32;
    let ex = (x1.max(0) as u32).min(w);
    let ey = (y1.max(0) as u32).min(h);
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    for y in sy..ey {
        for x in sx..ex {
            if let Some(m) = mask
                && m[(y * w + x) as usize] > 127
            {
                continue;
            }
            let p = img.get_pixel_mut(x, y);
            p[0] = (f32::from(p[0]) * inv + f32::from(color[0]) * a).round() as u8;
            p[1] = (f32::from(p[1]) * inv + f32::from(color[1]) * a).round() as u8;
            p[2] = (f32::from(p[2]) * inv + f32::from(color[2]) * a).round() as u8;
        }
    }
}

fn sample_region_luma(img: &RgbImage, x0: u32, y0: u32, rw: u32, rh: u32) -> f32 {
    let (w, h) = img.dimensions();
    let mut sum = 0.0_f64;
    let mut count = 0u64;
    for y in y0..(y0 + rh).min(h) {
        for x in x0..(x0 + rw).min(w) {
            sum += f64::from(pixel_luma(img.get_pixel(x, y)));
            count += 1;
        }
    }
    if count > 0 {
        (sum / count as f64) as f32
    } else {
        0.2
    }
}

#[inline]
fn pixel_luma(p: &Rgb<u8>) -> f32 {
    (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0
}

#[inline]
fn hash21(x: u32, y: u32) -> f32 {
    let mut n = x
        .wrapping_mul(374_761_393)
        .wrapping_add(y.wrapping_mul(668_265_263));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    (n as f32) / (u32::MAX as f32)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let k = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
    ]
}

#[inline]
fn add_rgb(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn scale_rgb(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn color_dist(a: [u8; 3], b: [u8; 3]) -> f32 {
    let dr = f32::from(a[0]) - f32::from(b[0]);
    let dg = f32::from(a[1]) - f32::from(b[1]);
    let db = f32::from(a[2]) - f32::from(b[2]);
    (dr * dr + dg * dg + db * db).sqrt()
}

fn boost_vibrance(rgb: [u8; 3]) -> [u8; 3] {
    let max_c = rgb[0].max(rgb[1]).max(rgb[2]).max(1) as f32;
    if max_c < 145.0 {
        let s = 175.0 / max_c;
        [
            (f32::from(rgb[0]) * s).clamp(0.0, 255.0) as u8,
            (f32::from(rgb[1]) * s).clamp(0.0, 255.0) as u8,
            (f32::from(rgb[2]) * s).clamp(0.0, 255.0) as u8,
        ]
    } else {
        rgb
    }
}

fn rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Checks if a file path points to a readable image and returns its extracted palette.
pub fn extract_palette_from_file(path: &Path) -> Result<ExtractedPalette, image::ImageError> {
    let img = image::open(path)?.to_rgb8();
    Ok(extract_palette_from_image(&img))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_scenes_render_with_day_night_variation_and_depth_mask() {
        assert_eq!(BUILTIN_SCENES.len(), 12);
        for desc in BUILTIN_SCENES {
            let noon = render_scene(desc.id, 96, 64, 12.5);
            let night = render_scene(desc.id, 96, 64, 1.5);
            assert_eq!(noon.image.dimensions(), (96, 64));
            assert_eq!(noon.foreground_mask.len(), 96 * 64);
            assert!(
                noon.foreground_mask.iter().any(|&v| v > 127),
                "scene {} missing foreground silhouette",
                desc.id
            );
            assert_ne!(
                noon.image.get_pixel(48, 8),
                night.image.get_pixel(48, 8),
                "scene {} sky did not change from noon to night",
                desc.id
            );
        }
    }

    #[test]
    fn depth_clock_occludes_foreground_and_calm_spot_avoids_busy_half() {
        let scene = render_scene("alpine-ridge", 240, 135, 17.5);
        let clocked = render_depth_clock(
            &scene,
            "17:30",
            Some("Sun 27 Dec"),
            DepthClockStyle::EditorialTall,
            true,
            0.66,
            0.92,
        );
        // Any foreground pixel must remain untouched when depth_occluded = true.
        for y in 0..135 {
            for x in 0..240 {
                if scene.foreground_mask[(y * 240 + x) as usize] > 127 {
                    assert_eq!(clocked.get_pixel(x, y), scene.image.get_pixel(x, y));
                }
            }
        }

        // Photo calm-spot test: top half flat calm, bottom half high-frequency checkerboard.
        let mut photo = RgbImage::from_pixel(160, 100, Rgb([20, 32, 56]));
        for y in 50..100 {
            for x in 0..160 {
                let c = if (x + y) % 2 == 0 { 250 } else { 10 };
                photo.put_pixel(x, y, Rgb([c, c, c]));
            }
        }
        let spot = find_calm_clock_spot(&photo);
        assert!(matches!(
            spot.placement,
            ClockPlacement::TopLeft | ClockPlacement::TopCenter | ClockPlacement::TopRight
        ));
        assert_eq!(spot.ink_hex, "#F8FAFC");
    }

    #[test]
    fn palette_extraction_and_disk_cache_prune_work() {
        let scene = render_scene("canyon-dusk", 128, 72, 18.2);
        let pal = extract_palette_from_image(&scene.image);
        assert!(pal.accent_hex.starts_with('#') && pal.accent_hex.len() == 7);
        assert!(pal.accent_secondary_hex.starts_with('#'));

        let tmp = tempfile::tempdir().expect("tempdir");
        let cache = SceneDiskCache::new(tmp.path().to_path_buf(), 4);
        for i in 0..6 {
            let _ = cache
                .store("alpine-ridge", 64, 64, i as f32, &scene.image)
                .expect("store");
        }
        let count = fs::read_dir(tmp.path()).expect("read").count();
        assert!(count <= 4);
    }
}
