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
    let p1 = vec2<f32>(0.35 + sin(u.time * 0.4) * 0.12, 0.45 + cos(u.time * 0.3) * 0.1);
    let p2 = u.mouse;
    let d1 = exp(-length(uv - p1) * 5.2) * (0.45 + u.bass * 0.45);
    let d2 = exp(-length(uv - p2) * 6.0) * 0.35;
    let col = vec3<f32>(0.05, 0.06, 0.09) + vec3<f32>(0.32, 0.71, 0.91) * (d1 + d2);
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
    let mid = abs(uv.y - 0.52);
    let amp = 0.04 + (0.14 + u.bass * 0.18) * abs(sin(uv.x * 36.0 + u.time * 2.0));
    let bar = smoothstep(amp, amp - 0.015, mid);
    let base = vec3<f32>(0.04, 0.05, 0.08);
    let glow = vec3<f32>(0.32, 0.71, 0.91) * bar * (0.65 + u.treble * 0.35);
    return vec4<f32>(clamp(base + glow, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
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
    let g = fract(sin(dot(floor(uv * 120.0), vec2<f32>(12.9898, 78.233))) * 43758.5453);
    let twinkle = 0.5 + 0.5 * sin(u.time * 1.4 + g * 20.0);
    let star = step(0.994, g) * twinkle;
    return vec4<f32>(vec3<f32>(0.015, 0.018, 0.025) + vec3<f32>(0.75, 0.88, 0.98) * star, 1.0);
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

/// Renders any built-in shader preset into an RGB image via CPU software fallback.
#[must_use]
pub fn render_shader_cpu_image(
    shader_id: &str,
    width: u32,
    height: u32,
    u: ShaderUniforms,
) -> RgbImage {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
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
                let p1x = 0.35 + (u.time * 0.4).sin() * 0.12;
                let p1y = 0.45 + (u.time * 0.3).cos() * 0.1;
                let d1 = (-((ux - p1x).hypot(uy - p1y) * 5.2)).exp() * (0.45 + u.bass * 0.45);
                let d2 = (-((ux - u.mouse[0]).hypot(uy - u.mouse[1]) * 6.0)).exp() * 0.35;
                (
                    0.05 + 0.32 * (d1 + d2),
                    0.06 + 0.71 * (d1 + d2),
                    0.09 + 0.91 * (d1 + d2),
                )
            }
            "audio-horizon" => {
                let mid = (uy - 0.52).abs();
                let amp = 0.035 + (0.14 + u.bass * 0.18) * (ux * 36.0 + u.time * 2.0).sin().abs();
                let bar = ((amp - mid) / 0.015).clamp(0.0, 1.0);
                (0.04 + 0.32 * bar, 0.05 + 0.71 * bar, 0.08 + 0.91 * bar)
            }
            "monolith-stars" => {
                let gx = (ux * 120.0).floor();
                let gy = (uy * 120.0).floor();
                let hval = ((gx * 12.9898 + gy * 78.233).sin() * 43_758.547)
                    .fract()
                    .abs();
                let star = if hval > 0.992 {
                    0.5 + 0.5 * (u.time * 1.4 + hval * 20.0).sin()
                } else {
                    0.0
                };
                (
                    0.015 + 0.75 * star,
                    0.018 + 0.88 * star,
                    0.025 + 0.98 * star,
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
        assert_eq!(BUILTIN_SHADERS.len(), 5);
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
