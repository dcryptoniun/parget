#![forbid(unsafe_code)]
//! Isolated `worker-wallpaper` binary entry point.

use clap::Parser;
use parget_core::{APP_NAME, PACKAGE_ID, SmartPauseRules};
use std::path::PathBuf;
use worker_wallpaper::{
    DEFAULT_AURORA_WGSL, ShaderUniforms, evaluate_smart_pause, probe_backend,
    render_aurora_frame_cpu,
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
    /// Render a single Aurora Mesh preview frame to PNG (uses CPU fallback when headless).
    #[arg(long)]
    render_frame: Option<PathBuf>,
    /// Output frame width.
    #[arg(long, default_value_t = 1280)]
    width: u32,
    /// Output frame height.
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// Optional shader path to inspect size/readability.
    #[arg(long)]
    shader: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();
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
        let len = std::fs::metadata(&shader_path)?.len();
        println!("shader '{}' loaded ({len} bytes)", shader_path.display());
    } else {
        tracing::debug!(
            bytes = DEFAULT_AURORA_WGSL.len(),
            "using built-in aurora shader"
        );
    }

    if let Some(out) = args.render_frame {
        let uniforms =
            ShaderUniforms::new(args.width as f32, args.height as f32, 0.5, 0.4, 1.5, None);
        render_aurora_frame_cpu(&out, args.width, args.height, uniforms)?;
        println!("rendered wallpaper frame to {}", out.display());
    }

    if args.status || std::env::args().len() == 1 {
        let report = serde_json::json!({
            "app": APP_NAME,
            "package_id": PACKAGE_ID,
            "backend": backend,
            "pause_decision": pause,
            "monitors": win_bridge::enumerate_monitors().unwrap_or_default(),
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
    }

    Ok(())
}
