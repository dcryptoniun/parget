#![forbid(unsafe_code)]
//! Isolated `worker-wallpaper` binary entry point.

use clap::Parser;
use parget_core::{APP_NAME, PACKAGE_ID, SmartPauseRules};
use std::path::PathBuf;
use worker_wallpaper::{
    BUILTIN_SHADERS, ShaderUniforms, evaluate_smart_pause, find_builtin_shader, full_wgsl_source,
    probe_backend, render_shader_cpu_image, validate_wgsl_structure,
};

#[derive(Debug, Parser)]
#[command(
    name = "worker-wallpaper",
    about = "Parget isolated GPU/CPU wallpaper worker"
)]
struct Args {
    /// Print probed renderer backend and smart-pause status as JSON.
    #[arg(long)]
    status: bool,
    /// List all 5 built-in WGSL live wallpaper shaders as JSON.
    #[arg(long)]
    list_shaders: bool,
    /// Render a single frame from a built-in shader preset to PNG.
    #[arg(long)]
    render_frame: Option<PathBuf>,
    /// Built-in shader preset ID (e.g. `aurora-mesh`, `basalt-waves`, `liquid-glass`, `audio-horizon`, `monolith-stars`).
    #[arg(long, default_value = "aurora-mesh")]
    preset: String,
    /// Output frame width.
    #[arg(long, default_value_t = 1280)]
    width: u32,
    /// Output frame height.
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// Optional external WGSL shader path to validate.
    #[arg(long)]
    shader: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();

    if args.list_shaders {
        let items: Vec<_> = BUILTIN_SHADERS
            .iter()
            .map(|s| {
                serde_json::json!({
                    "id": s.id,
                    "name": s.name,
                    "description": s.description,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items)?);
        return Ok(());
    }

    let backend = probe_backend(false, true);
    let power = win_bridge::query_power_status().ok();
    let pause = evaluate_smart_pause(
        &SmartPauseRules::default(),
        None,
        power.as_ref(),
        None,
        None,
    );

    if let Some(shader_path) = args.shader {
        let src = std::fs::read_to_string(&shader_path)?;
        validate_wgsl_structure(&src)?;
        println!(
            "validated WGSL shader '{}' ({} bytes)",
            shader_path.display(),
            src.len()
        );
    } else if let Some(s) = find_builtin_shader(&args.preset) {
        let full = full_wgsl_source(s);
        tracing::debug!(
            preset = s.id,
            bytes = full.len(),
            "loaded built-in WGSL shader"
        );
    }

    if let Some(out) = args.render_frame {
        let uniforms =
            ShaderUniforms::new(args.width as f32, args.height as f32, 0.5, 0.4, 1.5, None);
        let img = render_shader_cpu_image(&args.preset, args.width, args.height, uniforms);
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        img.save(&out)?;
        println!("rendered '{}' frame to {}", args.preset, out.display());
    }

    if args.status || std::env::args().len() == 1 {
        let report = serde_json::json!({
            "app": APP_NAME,
            "package_id": PACKAGE_ID,
            "backend": backend,
            "active_preset": args.preset,
            "shader_count": BUILTIN_SHADERS.len(),
            "pause_decision": pause,
            "monitors": win_bridge::enumerate_monitors().unwrap_or_default(),
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
    }

    Ok(())
}
