//! Built-in library of 5 Shadertoy-compatible WGSL live wallpaper shaders with CPU software renderers.

use crate::ShaderUniforms;
use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Descriptor for a built-in live wallpaper shader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltinShader {
    /// Slug identifier (e.g., `aurora-mesh`).
    pub id: &'static str,
    /// Human-readable display name.
    pub name: &'static str,
    /// Short description.
    pub description: &'static str,
    /// WGSL shader source code.
    pub wgsl: &'static str,
}

const SHARED_WGSL_PREFIX: &str = r#"
struct Uniforms {
    resolution: vec2<f32>,
    mouse: vec2<f32>,
    time: f32,
    bass: f32,
    mid: f32,
    treble: f32,
}

@group(0) @binding(0)
var<uniform> u: Uniforms;

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    return vec4<f32>(positions[idx], 0.0, 1.0);
}
"#;

/// All 5 built-in WGSL shader presets shipped with Parget.
pub const BUILTIN_SHADERS: &[BuiltinShader] = &[
    BuiltinShader {
        id: "aurora-mesh",
        name: "Aurora Mesh",
        description: "Flowing glacier-cerulean ribbon waves reactive to bass and mouse.",
        wgsl: crate::DEFAULT_AURORA_WGSL,
    },
    BuiltinShader {
        id: "basalt-waves",
        name: "Basalt Waves",
        description: "Layered architectural slate relief contours catching cool rim light.",
        wgsl: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / max(u.resolution, vec2<f32>(1.0));
    let w1 = sin(uv.x * 8.0 + u.time * 0.5) * 0.08;
    let w2 = cos(uv.y * 10.0 - u.time * 0.35 + u.mouse.x * 3.0) * 0.06;
    let h = fract((uv.y + w1 + w2) * 5.0);
    let shade = 0.06 + smoothstep(0.0, 0.9, h) * 0.14;
    let rim = smoothstep(0.88, 1.0, h) * (0.28 + u.bass * 0.3);
    return vec4<f32>(shade + rim * 0.3, shade + rim * 0.65, shade * 1.15 + rim, 1.0);
}
"#,
    },
    BuiltinShader {
        id: "liquid-glass",
        name: "Liquid Glass Orbs",
        description: "Soft drifting mineral glass lenses bending cool horizon light.",
        wgsl: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / max(u.resolution, vec2<f32>(1.0));
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let px = vec2<f32>(uv.x * aspect, uv.y);
    let p1 = vec2<f32>((0.36 + sin(u.time * 0.4) * 0.12) * aspect, 0.44 + cos(u.time * 0.3) * 0.08);
    let p2 = vec2<f32>((0.64 + cos(u.time * 0.25) * 0.10) * aspect, 0.58 + sin(u.time * 0.35) * 0.08);
    let pm = vec2<f32>(u.mouse.x * aspect, u.mouse.y);
    let d1 = exp(-length(px - p1) * 3.8) * (0.48 + u.bass * 0.38);
    let d2 = exp(-length(px - p2) * 4.4) * 0.36;
    let dm = exp(-length(px - pm) * 5.2) * 0.28;
    let rim = exp(-abs(length(px - p1) - 0.24) * 42.0) * 0.18;
    let glow = d1 + d2 + dm;
    let col = vec3<f32>(0.032, 0.040, 0.062) + vec3<f32>(0.22, 0.54, 0.74) * glow + vec3<f32>(0.55, 0.78, 0.92) * rim;
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#,
    },
    BuiltinShader {
        id: "audio-horizon",
        name: "Audio Horizon",
        description: "Calm horizon FFT reflection built for music desks.",
        wgsl: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / max(u.resolution, vec2<f32>(1.0));
    let horizon = 0.56;
    let dy = uv.y - horizon;
    let bar_count = 64.0;
    let bar_id = floor(uv.x * bar_count);
    let cell_x = fract(uv.x * bar_count);
    let mask_x = smoothstep(0.18, 0.28, cell_x) * (1.0 - smoothstep(0.72, 0.82, cell_x));
    let bx = bar_id / bar_count;
    let env = 0.35 + 0.65 * sin(bx * 3.14159265);
    let n1 = abs(sin(bar_id * 1.7 + u.time * 2.1));
    let n2 = abs(cos(bar_id * 0.63 - u.time * 1.4));
    let energy = mix(u.bass, u.treble, bx) * 0.9 + u.mid * 0.4;
    let amp = (0.018 + (0.06 + energy * 0.14) * env * (0.45 * n1 + 0.55 * n2));
    let is_above = step(dy, 0.0);
    let dist = abs(dy);
    let reflect_amp = amp * 0.48;
    let active_amp = mix(reflect_amp, amp, is_above);
    let in_bar = step(dist, active_amp) * mask_x;
    let seg = step(0.22, fract(dist * 90.0));
    let v_fade = 1.0 - clamp(dist / max(active_amp, 0.001), 0.0, 1.0);
    let strength = in_bar * seg * mix(0.26, 0.95, is_above) * (0.45 + 0.55 * v_fade);
    let line = exp(-dist * 260.0) * 0.25;
    let bg = vec3<f32>(0.035, 0.042, 0.058) + vec3<f32>(0.02, 0.03, 0.045) * (1.0 - uv.y);
    let col_bar = mix(vec3<f32>(0.24, 0.56, 0.78), vec3<f32>(0.68, 0.90, 0.98), clamp(dist / 0.18, 0.0, 1.0));
    let col = bg + col_bar * strength + vec3<f32>(0.42, 0.72, 0.88) * line;
    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#,
    },
    BuiltinShader {
        id: "monolith-stars",
        name: "Monolith Starfield",
        description: "Ultra-low-power OLED-safe deep charcoal star drift.",
        wgsl: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / max(u.resolution, vec2<f32>(1.0));
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>(uv.x * aspect, uv.y) * 34.0;
    let cell = floor(p);
    let local = fract(p) - vec2<f32>(0.5);
    let h1 = fract(sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453);
    let h2 = fract(sin(dot(cell, vec2<f32>(269.5, 183.3))) * 43758.5453);
    let offset = (vec2<f32>(h1, h2) - vec2<f32>(0.5)) * 0.58;
    let d = length(local - offset);
    let is_star = step(0.84, h1);
    let size = mix(0.06, 0.12, step(0.95, h1));
    let core = smoothstep(size, 0.0, d);
    let halo = exp(-d * 18.0) * 0.28 * step(0.94, h1);
    let twinkle = 0.65 + 0.35 * sin(u.time * (0.9 + h2 * 1.4) + h1 * 40.0);
    let star_val = is_star * (core + halo) * twinkle;
    let vig = 1.0 - smoothstep(0.25, 0.95, length(uv - vec2<f32>(0.5, 0.48)));
    let bg = vec3<f32>(0.012, 0.016, 0.024) + vec3<f32>(0.018, 0.026, 0.040) * vig;
    let tint = mix(vec3<f32>(0.76, 0.86, 0.98), vec3<f32>(0.96, 0.90, 0.82), step(0.97, h2));
    return vec4<f32>(clamp(bg + tint * star_val, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#,
    },
    BuiltinShader {
        id: "now-playing",
        name: "Now Playing Halo",
        description: "Ambient media-reactive halo with calm center visualizer and progress bar.",
        wgsl: r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / max(u.resolution, vec2<f32>(1.0));
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - 0.46);
    let halo = exp(-length(p) * 2.2) * (0.36 + u.bass * 0.28);
    let ring = exp(-abs(length(p) - (0.28 + u.mid * 0.04)) * 38.0) * 0.22;
    let bar_zone = step(0.24, uv.x) * step(uv.x, 0.76);
    let bx = floor((uv.x - 0.24) * 56.0);
    let cx = fract((uv.x - 0.24) * 56.0);
    let mask = smoothstep(0.22, 0.30, cx) * (1.0 - smoothstep(0.70, 0.78, cx)) * bar_zone;
    let amp = 0.01 + (0.045 + u.bass * 0.06) * abs(sin(bx * 1.4 + u.time * 2.2));
    let bars = step(abs(uv.y - 0.74), amp) * mask * 0.85;
    let bg = vec3<f32>(0.032, 0.038, 0.056);
    let glow = vec3<f32>(0.24, 0.62, 0.90) * halo + vec3<f32>(0.52, 0.56, 0.96) * ring;
    let bar_col = vec3<f32>(0.76, 0.92, 0.99) * bars;
    return vec4<f32>(clamp(bg + glow + bar_col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#,
    },
];

/// Looks up a built-in shader preset by ID.
#[must_use]
pub fn find_builtin_shader(id: &str) -> Option<&'static BuiltinShader> {
    BUILTIN_SHADERS
        .iter()
        .find(|s| s.id.eq_ignore_ascii_case(id))
}

/// Returns full standalone WGSL source combining shared uniforms + fragment body.
#[must_use]
pub fn full_wgsl_source(shader: &BuiltinShader) -> String {
    if shader.wgsl.contains("@vertex") {
        shader.wgsl.to_string()
    } else {
        format!("{SHARED_WGSL_PREFIX}\n{}", shader.wgsl)
    }
}

/// Validates basic WGSL shader structure (`@fragment` entrypoint present and non-empty).
pub fn validate_wgsl_structure(source: &str) -> Result<(), String> {
    if source.trim().is_empty() {
        return Err("WGSL shader source is empty".to_string());
    }
    if !source.contains("@fragment") {
        return Err("WGSL shader must declare a @fragment entry point".to_string());
    }
    if !source.contains("fn ") {
        return Err("WGSL shader must declare at least one function".to_string());
    }
    Ok(())
}

/// Parses a `#RRGGBB` hex string into normalized linear-ready `[r, g, b]` floats in `0.0..=1.0`.
#[must_use]
pub fn parse_hex_rgb(hex: &str) -> Option<[f32; 3]> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some([
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    ])
}

/// Renders any built-in shader preset into an RGB image via CPU software fallback.
#[must_use]
pub fn render_shader_cpu_image(
    shader_id: &str,
    width: u32,
    height: u32,
    u: ShaderUniforms,
) -> RgbImage {
    render_shader_cpu_image_tinted(shader_id, width, height, u, None)
}

/// Renders a built-in shader with an optional dynamic dominant accent RGB (`0.0..=1.0`).
#[must_use]
pub fn render_shader_cpu_image_tinted(
    shader_id: &str,
    width: u32,
    height: u32,
    u: ShaderUniforms,
    accent_rgb: Option<[f32; 3]>,
) -> RgbImage {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
    let aspect = w as f32 / h as f32;
    let [ar, ag, ab] = accent_rgb.unwrap_or([0.24, 0.62, 0.90]);
    let mut img = RgbImage::new(w, h);

    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let ux = x as f32 / w as f32;
        let uy = y as f32 / h as f32;
        let (r, g, b) = match shader_id {
            "basalt-waves" => {
                let w1 = (ux * 8.0 + u.time * 0.5).sin() * 0.08;
                let w2 = (uy * 10.0 - u.time * 0.35 + u.mouse[0] * 3.0).cos() * 0.06;
                let f = ((uy + w1 + w2) * 5.0).fract().abs();
                let shade = 0.055 + f * 0.14;
                let rim = ((f - 0.88) / 0.12).clamp(0.0, 1.0) * (0.28 + u.bass * 0.3);
                (shade + rim * 0.3, shade + rim * 0.65, shade * 1.15 + rim)
            }
            "liquid-glass" => {
                let p1x = (0.36 + (u.time * 0.4).sin() * 0.12) * aspect;
                let p1y = 0.44 + (u.time * 0.3).cos() * 0.08;
                let p2x = (0.64 + (u.time * 0.25).cos() * 0.10) * aspect;
                let p2y = 0.58 + (u.time * 0.35).sin() * 0.08;
                let px = ux * aspect;
                let d1 = (-((px - p1x).hypot(uy - p1y) * 3.8)).exp() * (0.48 + u.bass * 0.38);
                let d2 = (-((px - p2x).hypot(uy - p2y) * 4.4)).exp() * 0.36;
                let dm = (-((px - u.mouse[0] * aspect).hypot(uy - u.mouse[1]) * 5.2)).exp() * 0.28;
                let rim1 = (-((((px - p1x).hypot(uy - p1y) - 0.24).abs()) * 42.0)).exp() * 0.18;
                let glow = d1 + d2 + dm;
                (
                    0.032 + 0.22 * glow + 0.55 * rim1,
                    0.040 + 0.54 * glow + 0.78 * rim1,
                    0.062 + 0.74 * glow + 0.92 * rim1,
                )
            }
            "audio-horizon" => {
                let horizon = 0.56;
                let dy = uy - horizon;
                let is_above = dy <= 0.0;
                let dist = dy.abs();
                let bar_count = 64.0;
                let scaled_x = ux * bar_count;
                let bar_id = scaled_x.floor();
                let cell_x = scaled_x.fract();
                let mask_x = if (0.20..=0.80).contains(&cell_x) {
                    ((cell_x - 0.20).min(0.80 - cell_x) / 0.08).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bx = bar_id / bar_count;
                let env = 0.30 + 0.70 * (bx * std::f32::consts::PI).sin();
                let n1 = (bar_id * 1.7 + u.time * 2.1).sin().abs();
                let n2 = (bar_id * 0.63 - u.time * 1.4).cos().abs();
                let energy = u.bass * (1.0 - bx) + u.treble * bx + u.mid * 0.45;
                let amp = 0.02 + (0.09 + energy * 0.13) * env * (0.45 * n1 + 0.55 * n2);
                let active_amp = if is_above { amp } else { amp * 0.46 };
                let in_bar = if dist <= active_amp { mask_x } else { 0.0 };
                let seg_f = (dist * 72.0).fract();
                let seg = if seg_f >= 0.26 { 1.0 } else { 0.0 };
                let v_fade = 1.0 - (dist / active_amp.max(0.001)).clamp(0.0, 1.0);
                let side_mul = if is_above { 0.92 } else { 0.28 };
                let strength = in_bar * seg * side_mul * (0.42 + 0.58 * v_fade);
                let line = (-(dist * 240.0)).exp() * 0.24;
                let top_t = (1.0 - uy).clamp(0.0, 1.0);
                let grad_t = (dist / 0.18).clamp(0.0, 1.0);
                let br = 0.22 + 0.46 * grad_t;
                let bg_c = 0.54 + 0.36 * grad_t;
                let bb = 0.76 + 0.22 * grad_t;
                (
                    0.032 + 0.018 * top_t + br * strength + 0.42 * line,
                    0.038 + 0.026 * top_t + bg_c * strength + 0.70 * line,
                    0.052 + 0.040 * top_t + bb * strength + 0.86 * line,
                )
            }
            "monolith-stars" => {
                let px = ux * aspect * 34.0;
                let py = uy * 34.0;
                let cx = px.floor();
                let cy = py.floor();
                let lx = px.fract() - 0.5;
                let ly = py.fract() - 0.5;
                let h1 = ((cx * 127.1 + cy * 311.7).sin() * 43_758.547).fract().abs();
                let h2 = ((cx * 269.5 + cy * 183.3).sin() * 43_758.547).fract().abs();
                let ox = (h1 - 0.5) * 0.56;
                let oy = (h2 - 0.5) * 0.56;
                let d = (lx - ox).hypot(ly - oy);
                let is_star = h1 > 0.84;
                let bright = if is_star {
                    let radius = if h1 > 0.96 { 0.125 } else { 0.075 };
                    let core = ((radius - d) / radius).clamp(0.0, 1.0);
                    let core_s = core * core * (3.0 - 2.0 * core);
                    let halo = if h1 > 0.94 {
                        (-(d * 14.0)).exp() * 0.32
                    } else {
                        0.0
                    };
                    let twinkle = 0.62 + 0.38 * (u.time * (0.9 + h2 * 1.4) + h1 * 40.0).sin();
                    (core_s + halo) * twinkle
                } else {
                    0.0
                };
                let vig = (1.0 - ((ux - 0.5).hypot(uy - 0.48) / 0.85)).clamp(0.0, 1.0);
                let (tr, tg, tb) = if h2 > 0.90 {
                    (0.96, 0.88, 0.78)
                } else {
                    (0.76, 0.86, 0.98)
                };
                (
                    0.014 + 0.020 * vig + tr * bright,
                    0.018 + 0.028 * vig + tg * bright,
                    0.026 + 0.044 * vig + tb * bright,
                )
            }
            "now-playing" => {
                let dx = (ux - 0.5) * aspect;
                let dy = uy - 0.44;
                let dist = dx.hypot(dy);
                let halo = (-(dist * 2.3)).exp() * (0.36 + u.bass * 0.28);
                let ring = (-((dist - (0.28 + u.mid * 0.035)).abs() * 36.0)).exp() * 0.24;
                let in_bar_zone = (0.22..=0.78).contains(&ux);
                let bar_val = if in_bar_zone {
                    let scaled = (ux - 0.22) * 56.0;
                    let bid = scaled.floor();
                    let cx = scaled.fract();
                    let mask = if (0.22..=0.78).contains(&cx) {
                        1.0
                    } else {
                        0.0
                    };
                    let amp =
                        0.012 + (0.045 + u.bass * 0.055) * (bid * 1.4 + u.time * 2.2).sin().abs();
                    if (uy - 0.74).abs() <= amp {
                        mask * 0.85
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                // Subtle progress hairline along y = 0.84.
                let progress = (u.time * 0.04).fract();
                let track = if (uy - 0.84).abs() < 0.004 && (0.26..=0.74).contains(&ux) {
                    if ux <= 0.26 + 0.48 * progress {
                        0.85
                    } else {
                        0.18
                    }
                } else {
                    0.0
                };
                (
                    0.030 + ar * halo + (0.4 * ar + 0.35) * ring + 0.74 * bar_val + 0.72 * track,
                    0.036 + ag * halo + (0.4 * ag + 0.30) * ring + 0.90 * bar_val + 0.88 * track,
                    0.054 + ab * halo + (0.4 * ab + 0.56) * ring + 0.99 * bar_val + 0.98 * track,
                )
            }
            _ => {
                // aurora-mesh
                let wave = (ux * TAU + u.time * 0.8 + u.mouse[0] * 2.0).sin() * 0.16;
                let band = (-((uy - (0.48 + wave)).abs()) * 5.0).exp() * (0.55 + u.bass * 0.65);
                let top_grad = (1.0 - uy) * (0.28 + u.mid * 0.35);
                (
                    0.04 + 0.22 * band + 0.50 * top_grad,
                    0.05 + 0.74 * band + 0.55 * top_grad,
                    0.09 + 0.97 * band + 0.97 * top_grad,
                )
            }
        };
        *pixel = Rgb([
            (r.clamp(0.0, 1.0) * 255.0) as u8,
            (g.clamp(0.0, 1.0) * 255.0) as u8,
            (b.clamp(0.0, 1.0) * 255.0) as u8,
        ]);
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_shaders_validate_and_render_cpu() {
        assert_eq!(BUILTIN_SHADERS.len(), 6);
        let u = ShaderUniforms::new(64.0, 64.0, 0.5, 0.5, 1.0, None);
        for s in BUILTIN_SHADERS {
            let full = full_wgsl_source(s);
            assert!(
                validate_wgsl_structure(&full).is_ok(),
                "shader {} invalid",
                s.id
            );
            let img = render_shader_cpu_image(s.id, 64, 64, u);
            assert_eq!(img.dimensions(), (64, 64));
        }
    }
}
