#![forbid(unsafe_code)]
//! Native Parget screensaver binary (`parget-saver.scr` on Windows).
//!
//! Supports standard Windows screensaver switches: `/s` (Show), `/c` (Configure), `/p` (Preview).

use module_lockscreen::{
    ScreensaverMode, ambient_clock_strings, handle_saver_wake, parse_screensaver_args,
};
use parget_core::{APP_NAME, MSIX_IDENTITY, PargetConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = parse_screensaver_args(std::env::args().skip(1));
    let cfg =
        PargetConfig::load_from_path(&PargetConfig::default_config_path()).unwrap_or_default();
    let backend = worker_wallpaper::probe_backend(false, true);
    let (time_str, date_str) = ambient_clock_strings();

    match mode {
        ScreensaverMode::Configure => {
            println!(
                "{APP_NAME} Screensaver ({MSIX_IDENTITY}) — open Control Hub > Lockscreen to configure."
            );
        }
        ScreensaverMode::Preview => {
            println!("{APP_NAME} Screensaver Preview — {time_str} ({date_str})");
        }
        ScreensaverMode::Show => {
            let payload = serde_json::json!({
                "mode": "show",
                "app": APP_NAME,
                "msix_identity": MSIX_IDENTITY,
                "time": time_str,
                "date": date_str,
                "require_password_on_wake": cfg.lockscreen.require_password_on_wake,
                "backend": backend,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
            handle_saver_wake(&cfg.lockscreen)?;
        }
    }

    Ok(())
}
