#![forbid(unsafe_code)]
//! Isolated live wallpaper renderer engine for Parget.
//!
//! Features Shadertoy-compatible WGSL uniforms (`iTime`, `iResolution`, `iMouse`, `iAudioFFT`),
//! 2.5D mouse-reactive depth parallax math, multi-monitor span/duplicate layout calculation,
//! Lively-parity+ smart pause evaluation, and automatic GPU-to-CPU software fallback.

pub mod desktop_features;
pub mod effects;
pub mod scenes;
pub mod shaders;

pub use desktop_features::{
    ImageDiffReport, PlaylistPlayer, ScannedWallpaperEntry, TryOnDesktopSession,
    WallpaperAssetKind, apply_adjustments, apply_wallpaper_fit, compare_image_files,
    compare_images, scan_wallpaper_folder,
};
pub use effects::{
    SlideTransition, SlideshowController, VideoFormat, VideoPlaybackState, blend_frames,
    detect_video_format, render_depth_parallax,
};
pub use scenes::{
    BUILTIN_SCENES, CalmSpotResult, ClockPlacement, DepthClockStyle, ExtractedPalette,
    RenderedScene, SceneDescriptor, SceneDiskCache, default_scene_cache_dir,
    extract_palette_from_file, extract_palette_from_image, find_calm_clock_spot, find_scene,
    quantize_10min_bucket, render_depth_clock, render_scene, render_scene_cached,
};
pub use shaders::{
    BUILTIN_SHADERS, BuiltinShader, find_builtin_shader, full_wgsl_source, parse_hex_rgb,
    render_shader_cpu_image, render_shader_cpu_image_tinted, validate_wgsl_structure,
};

use anim_engine::{Spring2D, SpringConfig};
use bytemuck::{Pod, Zeroable};
use data_engine::SpectrumFrame;
use image::{Rgb, RgbImage};
use parget_core::{GpuPreference, MultiMonitorMode, SmartPauseRules};
use serde::{Deserialize, Serialize};
use std::path::Path;
use win_bridge::{ForegroundAppInfo, PowerStatus, Rect};

/// Built-in WGSL Aurora Mesh shader compatible with Shadertoy-style uniforms.
pub const DEFAULT_AURORA_WGSL: &str = r#"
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
    let p = positions[idx];
    return vec4<f32>(p, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pos.xy / max(u.resolution, vec2<f32>(1.0, 1.0));
    let wave = sin(uv.x * 6.28318 + u.time * 0.8 + u.mouse.x * 2.0) * 0.16;
    let band = exp(-abs(uv.y - (0.48 + wave)) * 5.0) * (0.55 + u.bass * 0.65);
    let sky = vec3<f32>(0.22, 0.74, 0.97) * band;
    let indigo = vec3<f32>(0.50, 0.55, 0.97) * (1.0 - uv.y) * (0.28 + u.mid * 0.35);
    let base = vec3<f32>(0.04, 0.05, 0.09);
    let color = clamp(base + sky + indigo, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(color, 1.0);
}
"#;

/// GPU uniform buffer matching Shadertoy-style semantics (`iTime`, `iResolution`, `iMouse`, `iAudioFFT`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable, PartialEq)]
pub struct ShaderUniforms {
    /// Viewport width and height in pixels (`iResolution.xy`).
    pub resolution: [f32; 2],
    /// Normalized cursor coordinates `0.0..=1.0` (`iMouse.xy`).
    pub mouse: [f32; 2],
    /// Elapsed time in seconds (`iTime`).
    pub time: f32,
    /// Low-frequency FFT energy (`iAudioFFT.x`).
    pub bass: f32,
    /// Mid-frequency FFT energy (`iAudioFFT.y`).
    pub mid: f32,
    /// High-frequency FFT energy (`iAudioFFT.z`).
    pub treble: f32,
}

impl ShaderUniforms {
    /// Constructs a uniform frame from runtime values.
    #[must_use]
    pub fn new(
        width: f32,
        height: f32,
        mouse_x: f32,
        mouse_y: f32,
        time: f32,
        spectrum: Option<&SpectrumFrame>,
    ) -> Self {
        Self {
            resolution: [width.max(1.0), height.max(1.0)],
            mouse: [mouse_x.clamp(0.0, 1.0), mouse_y.clamp(0.0, 1.0)],
            time,
            bass: spectrum.map_or(0.0, |s| s.bass),
            mid: spectrum.map_or(0.0, |s| s.mid),
            treble: spectrum.map_or(0.0, |s| s.treble),
        }
    }
}

/// Selected rendering backend after probing hardware adapters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RendererBackend {
    /// Native hardware GPU via `wgpu` (DX12 / Vulkan / Metal / GL).
    HardwareGpu {
        /// Adapter display name.
        adapter_name: String,
        /// Graphics API backend string.
        api: String,
    },
    /// Automatic CPU software rasterizer fallback when GPU is absent or saturated.
    SoftwareFallback {
        /// Reason fallback was engaged.
        reason: String,
    },
}

/// Probes available `wgpu` adapters and falls back cleanly to CPU software rendering if unavailable.
#[must_use]
pub fn probe_backend(gpu_saturated: bool, allow_software_fallback: bool) -> RendererBackend {
    probe_backend_with_preference(
        GpuPreference::Integrated,
        gpu_saturated,
        allow_software_fallback,
    )
}

/// Probes `wgpu` adapters respecting [`GpuPreference`] (`Integrated` keeps discrete GPUs at 0% on hybrid laptops).
#[must_use]
pub fn probe_backend_with_preference(
    preference: GpuPreference,
    gpu_saturated: bool,
    allow_software_fallback: bool,
) -> RendererBackend {
    if gpu_saturated && allow_software_fallback {
        return RendererBackend::SoftwareFallback {
            reason: "GPU queue saturated by foreground workload".to_string(),
        };
    }

    let power_preference = match preference {
        GpuPreference::Integrated => wgpu::PowerPreference::LowPower,
        GpuPreference::Auto => wgpu::PowerPreference::None,
        GpuPreference::Discrete => wgpu::PowerPreference::HighPerformance,
    };

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter_opt = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }));

    match adapter_opt {
        Ok(adapter) => {
            let info = adapter.get_info();
            if info.device_type == wgpu::DeviceType::Cpu {
                RendererBackend::SoftwareFallback {
                    reason: format!("CPU adapter detected: {}", info.name),
                }
            } else {
                RendererBackend::HardwareGpu {
                    adapter_name: info.name,
                    api: format!("{:?}", info.backend),
                }
            }
        }
        Err(err) => RendererBackend::SoftwareFallback {
            reason: format!("no hardware GPU adapter available ({err})"),
        },
    }
}

/// Supported live wallpaper content kinds inside `.pgwall` bundles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WallpaperSource {
    /// GPU WGSL fragment shader.
    WgslShader {
        /// Relative shader path.
        shader: String,
    },
    /// Hardware-decoded video file (MP4/WebM/MKV/MOV).
    Video {
        /// Relative video path.
        video: String,
    },
    /// 2.5D mouse-reactive depth-map parallax image.
    DepthParallax {
        /// Color albedo image path.
        image: String,
        /// Grayscale depth map path.
        depth_map: String,
        /// Parallax intensity factor.
        strength: u32,
    },
    /// GPU crossfade/wipe image slideshow.
    Slideshow {
        /// Image sequence paths.
        images: Vec<String>,
        /// Interval per slide in seconds.
        interval_secs: u32,
    },
}

/// Decision returned by smart pause rule evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PauseDecision {
    /// True when wallpaper rendering should pause.
    pub should_pause: bool,
    /// Human-readable reason.
    pub reason: String,
}

/// Evaluates smart-pause rules including optional `other_audio_playing` state.
#[must_use]
pub fn evaluate_smart_pause_with_audio(
    rules: &SmartPauseRules,
    foreground: Option<&ForegroundAppInfo>,
    power: Option<&PowerStatus>,
    gpu_usage_percent: Option<u8>,
    target_monitor_id: Option<&str>,
    other_audio_playing: bool,
) -> PauseDecision {
    if rules.pause_on_other_audio && other_audio_playing {
        return PauseDecision {
            should_pause: true,
            reason: "Another app is playing audio".to_string(),
        };
    }
    evaluate_smart_pause(
        rules,
        foreground,
        power,
        gpu_usage_percent,
        target_monitor_id,
    )
}

/// Evaluates Lively-parity+ smart pause rules against current system state.
#[must_use]
pub fn evaluate_smart_pause(
    rules: &SmartPauseRules,
    foreground: Option<&ForegroundAppInfo>,
    power: Option<&PowerStatus>,
    gpu_usage_percent: Option<u8>,
    target_monitor_id: Option<&str>,
) -> PauseDecision {
    if let Some(p) = power {
        if rules.pause_on_rdp && p.is_remote_session {
            return PauseDecision {
                should_pause: true,
                reason: "Remote Desktop (RDP) session active".to_string(),
            };
        }
        if rules.pause_on_battery_saver && p.battery_saver {
            return PauseDecision {
                should_pause: true,
                reason: "Battery Saver active".to_string(),
            };
        }
        if rules.pause_on_battery && p.on_battery {
            return PauseDecision {
                should_pause: true,
                reason: "Running on battery power".to_string(),
            };
        }
    }

    if rules.gpu_usage_threshold_percent > 0
        && let Some(usage) = gpu_usage_percent
        && usage >= rules.gpu_usage_threshold_percent
    {
        return PauseDecision {
            should_pause: true,
            reason: format!(
                "GPU usage {usage}% >= threshold {}%",
                rules.gpu_usage_threshold_percent
            ),
        };
    }

    if let Some(fg) = foreground {
        let same_monitor = !rules.per_monitor_pause
            || target_monitor_id.is_none()
            || fg.monitor_id.as_deref() == target_monitor_id;

        if same_monitor && rules.pause_on_fullscreen && fg.is_fullscreen {
            return PauseDecision {
                should_pause: true,
                reason: format!("Fullscreen app '{}' active", fg.process_name),
            };
        }
        if same_monitor && rules.pause_on_maximized && fg.is_maximized {
            return PauseDecision {
                should_pause: true,
                reason: format!("Maximized app '{}' active", fg.process_name),
            };
        }
        if rules
            .excluded_processes
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&fg.process_name))
        {
            return PauseDecision {
                should_pause: true,
                reason: format!("Excluded process '{}' active", fg.process_name),
            };
        }
    }

    PauseDecision {
        should_pause: false,
        reason: "Active".to_string(),
    }
}

/// Computes multi-monitor UV crop rectangles for `Independent`, `Span`, and `Duplicate` modes.
#[must_use]
pub fn compute_monitor_layout(
    mode: MultiMonitorMode,
    monitors: &[Rect],
) -> Vec<(f32, f32, f32, f32)> {
    if monitors.is_empty() {
        return Vec::new();
    }
    match mode {
        MultiMonitorMode::Independent | MultiMonitorMode::Duplicate => {
            vec![(0.0, 0.0, 1.0, 1.0); monitors.len()]
        }
        MultiMonitorMode::Span => {
            let min_x = monitors.iter().map(|m| m.x).min().unwrap_or(0) as f32;
            let min_y = monitors.iter().map(|m| m.y).min().unwrap_or(0) as f32;
            let max_x = monitors.iter().map(|m| m.x + m.width).max().unwrap_or(1) as f32;
            let max_y = monitors.iter().map(|m| m.y + m.height).max().unwrap_or(1) as f32;
            let total_w = (max_x - min_x).max(1.0);
            let total_h = (max_y - min_y).max(1.0);
            monitors
                .iter()
                .map(|m| {
                    (
                        (m.x as f32 - min_x) / total_w,
                        (m.y as f32 - min_y) / total_h,
                        m.width as f32 / total_w,
                        m.height as f32 / total_h,
                    )
                })
                .collect()
        }
    }
}

/// Per-monitor wallpaper assignment and smart-pause state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorWallpaperState {
    /// Display identifier (e.g., `\\.\DISPLAY1` or `DISPLAY1`).
    pub monitor_id: String,
    /// Assigned shader preset ID or bundle source identifier.
    pub shader_id: String,
    /// Manual user pause override.
    pub manual_paused: bool,
    /// Last evaluated automatic pause decision.
    pub auto_decision: PauseDecision,
    /// UV crop rectangle `(u, v, width, height)` in normalized space.
    pub uv_rect: (f32, f32, f32, f32),
}

impl MonitorWallpaperState {
    /// True if rendering should be paused due to either manual override or smart-pause rules.
    #[must_use]
    pub const fn is_paused(&self) -> bool {
        self.manual_paused || self.auto_decision.should_pause
    }
}

/// Manages independent wallpaper assignments and smart-pause decisions across multiple monitors.
#[derive(Debug, Clone, Default)]
pub struct PerMonitorWallpaperManager {
    monitors: Vec<MonitorWallpaperState>,
    mode: MultiMonitorMode,
}

impl PerMonitorWallpaperManager {
    /// Initializes monitor assignments from detected [`win_bridge::MonitorInfo`] descriptors.
    #[must_use]
    pub fn from_monitors(
        monitors: &[win_bridge::MonitorInfo],
        default_shader_id: &str,
        mode: MultiMonitorMode,
    ) -> Self {
        let rects: Vec<Rect> = monitors.iter().map(|m| m.bounds).collect();
        let uvs = compute_monitor_layout(mode, &rects);
        let entries = monitors
            .iter()
            .zip(uvs)
            .map(|(m, uv)| MonitorWallpaperState {
                monitor_id: m.id.clone(),
                shader_id: default_shader_id.to_string(),
                manual_paused: false,
                auto_decision: PauseDecision {
                    should_pause: false,
                    reason: "Active".to_string(),
                },
                uv_rect: uv,
            })
            .collect();
        Self {
            monitors: entries,
            mode,
        }
    }

    /// Assigns a shader preset ID to a specific monitor (`None` updates all monitors).
    pub fn set_shader(&mut self, monitor_id: Option<&str>, shader_id: &str) {
        for entry in &mut self.monitors {
            if monitor_id.is_none() || monitor_id == Some(entry.monitor_id.as_str()) {
                entry.shader_id = shader_id.to_string();
            }
        }
    }

    /// Updates manual pause override for one or all monitors.
    pub fn set_manual_pause(&mut self, monitor_id: Option<&str>, paused: bool) {
        for entry in &mut self.monitors {
            if monitor_id.is_none() || monitor_id == Some(entry.monitor_id.as_str()) {
                entry.manual_paused = paused;
            }
        }
    }

    /// Recomputes UV layouts for a new [`MultiMonitorMode`].
    pub fn set_mode(&mut self, mode: MultiMonitorMode, rects: &[Rect]) {
        self.mode = mode;
        let uvs = compute_monitor_layout(mode, rects);
        for (entry, uv) in self.monitors.iter_mut().zip(uvs) {
            entry.uv_rect = uv;
        }
    }

    /// Re-evaluates smart-pause rules independently for every monitor.
    pub fn evaluate_all(
        &mut self,
        rules: &SmartPauseRules,
        foreground: Option<&ForegroundAppInfo>,
        power: Option<&PowerStatus>,
        gpu_usage_percent: Option<u8>,
    ) {
        for entry in &mut self.monitors {
            entry.auto_decision = evaluate_smart_pause(
                rules,
                foreground,
                power,
                gpu_usage_percent,
                Some(entry.monitor_id.as_str()),
            );
        }
    }

    /// Returns current monitor wallpaper states.
    #[must_use]
    pub fn states(&self) -> &[MonitorWallpaperState] {
        &self.monitors
    }

    /// Returns active multi-monitor mode.
    #[must_use]
    pub const fn mode(&self) -> MultiMonitorMode {
        self.mode
    }
}

/// Smooth spring controller for 2.5D mouse-reactive depth parallax offsets.
#[derive(Debug, Clone)]
pub struct ParallaxOffset {
    spring: Spring2D,
}

impl Default for ParallaxOffset {
    fn default() -> Self {
        Self {
            spring: Spring2D::new(0.0, 0.0, SpringConfig::gentle()),
        }
    }
}

impl ParallaxOffset {
    /// Updates cursor target (`-1.0..=1.0`).
    pub fn set_cursor(&mut self, nx: f32, ny: f32) {
        self.spring
            .set_target(nx.clamp(-1.0, 1.0), ny.clamp(-1.0, 1.0));
    }

    /// Steps parallax spring and returns `(dx, dy)` in UV space scaled by `depth` and `strength`.
    pub fn sample_uv_offset(
        &mut self,
        dt_secs: f32,
        depth: f32,
        strength: f32,
        reduce_motion: bool,
    ) -> (f32, f32) {
        self.spring.tick(dt_secs, reduce_motion);
        let d = depth.clamp(0.0, 1.0) * strength.clamp(0.0, 0.15);
        (self.spring.x.value * d, self.spring.y.value * d)
    }
}

/// CPU software fallback rasterizer rendering the Aurora Mesh shader into a PNG image.
pub fn render_aurora_frame_cpu(
    output_path: &Path,
    width: u32,
    height: u32,
    uniforms: ShaderUniforms,
) -> Result<(), image::ImageError> {
    let w = width.clamp(64, 3840);
    let h = height.clamp(64, 2160);
    let mut img = RgbImage::new(w, h);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let ux = x as f32 / w as f32;
        let uy = y as f32 / h as f32;
        let wave = (ux * std::f32::consts::TAU + uniforms.time * 0.8 + uniforms.mouse[0] * 2.0)
            .sin()
            * 0.16;
        let band = (-((uy - (0.48 + wave)).abs()) * 5.0).exp() * (0.55 + uniforms.bass * 0.65);
        let r =
            (0.04 + 0.22 * band + 0.50 * (1.0 - uy) * (0.28 + uniforms.mid * 0.35)).clamp(0.0, 1.0);
        let g =
            (0.05 + 0.74 * band + 0.55 * (1.0 - uy) * (0.28 + uniforms.mid * 0.35)).clamp(0.0, 1.0);
        let b =
            (0.09 + 0.97 * band + 0.97 * (1.0 - uy) * (0.28 + uniforms.mid * 0.35)).clamp(0.0, 1.0);
        *pixel = Rgb([(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]);
    }
    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    img.save(output_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_pause_rules_detect_fullscreen_battery_and_process() {
        let rules = SmartPauseRules::default();
        let fs_app = ForegroundAppInfo {
            title: "Game".to_string(),
            process_name: "game.exe".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            is_maximized: true,
            is_fullscreen: true,
            is_start_menu: false,
            monitor_id: Some("DISPLAY1".to_string()),
        };
        assert!(
            evaluate_smart_pause(&rules, Some(&fs_app), None, Some(20), Some("DISPLAY1"))
                .should_pause
        );
        assert!(
            !evaluate_smart_pause(&rules, Some(&fs_app), None, Some(20), Some("DISPLAY2"))
                .should_pause
        );

        let battery = PowerStatus {
            on_battery: true,
            battery_saver: false,
            battery_percent: Some(45),
            is_remote_session: false,
        };
        assert!(evaluate_smart_pause(&rules, None, Some(&battery), None, None).should_pause);
    }

    #[test]
    fn span_layout_partitions_dual_monitors() {
        let monitors = [
            Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            Rect {
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
            },
        ];
        let uvs = compute_monitor_layout(MultiMonitorMode::Span, &monitors);
        assert_eq!(uvs.len(), 2);
        assert!((uvs[0].0 - 0.0).abs() < 1e-4);
        assert!((uvs[1].0 - 0.5).abs() < 1e-4);
        assert!((uvs[1].2 - 0.5).abs() < 1e-4);
    }

    #[test]
    fn cpu_fallback_renders_aurora_png() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("frame.png");
        let u = ShaderUniforms::new(320.0, 180.0, 0.5, 0.5, 1.2, None);
        render_aurora_frame_cpu(&path, 320, 180, u).expect("render");
        assert!(path.exists());
    }

    #[test]
    fn per_monitor_manager_tracks_independent_shaders_and_pause() {
        let monitors = [
            win_bridge::MonitorInfo {
                id: "DISPLAY1".to_string(),
                name: "Primary".to_string(),
                primary: true,
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
                work_area: Rect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1032,
                },
                dpi_scale_percent: 100,
            },
            win_bridge::MonitorInfo {
                id: "DISPLAY2".to_string(),
                name: "Secondary".to_string(),
                primary: false,
                bounds: Rect {
                    x: 1920,
                    y: 0,
                    width: 1920,
                    height: 1080,
                },
                work_area: Rect {
                    x: 1920,
                    y: 0,
                    width: 1920,
                    height: 1032,
                },
                dpi_scale_percent: 100,
            },
        ];
        let mut mgr = PerMonitorWallpaperManager::from_monitors(
            &monitors,
            "aurora-mesh",
            MultiMonitorMode::Independent,
        );
        mgr.set_shader(Some("DISPLAY2"), "basalt-waves");
        assert_eq!(mgr.states()[0].shader_id, "aurora-mesh");
        assert_eq!(mgr.states()[1].shader_id, "basalt-waves");

        let fg = ForegroundAppInfo {
            title: "Game".to_string(),
            process_name: "game.exe".to_string(),
            bounds: monitors[0].bounds,
            is_maximized: true,
            is_fullscreen: true,
            is_start_menu: false,
            monitor_id: Some("DISPLAY1".to_string()),
        };
        mgr.evaluate_all(&SmartPauseRules::default(), Some(&fg), None, Some(15));
        assert!(mgr.states()[0].is_paused());
        assert!(!mgr.states()[1].is_paused());
    }
}
