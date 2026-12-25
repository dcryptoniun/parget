#![forbid(unsafe_code)]
//! `parget-hub` — 100% Native Rust Control Hub binary (Zero WebView, Zero Electron).

mod app;
mod theme;

use app::PargetHubApp;
use clap::Parser;
use parget_core::APP_NAME;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "parget-hub",
    about = "Parget Control Hub & .pg* Package Installer"
)]
struct Args {
    /// Open a `.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, or `.pgpack` in the Installer modal.
    #[arg(long)]
    install: Option<PathBuf>,
}

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    win_bridge::install_panic_restore_hook(win_bridge::restore_stock_taskbar_raw);

    let args = Args::parse();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{APP_NAME} Control Hub"))
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([840.0, 560.0]),
        ..eframe::NativeOptions::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(PargetHubApp::new(cc, args.install)))),
    )
}
