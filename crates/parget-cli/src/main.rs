#![forbid(unsafe_code)]
//! `parget` command-line interface for automation, `.pg*` packaging, Rainmeter `.ini` import,
//! suite `.pgpack` backup/restore, fuzzy command palette, live IPC control, and diagnostics.

use clap::{Parser, Subcommand};
use data_engine::{AudioSpectrumAnalyzer, SensorCollector, eval_expression, generate_demo_samples};
use ed25519_dalek::SigningKey;
use module_flyouts::{compute_surface_alpha, to_bridge_kind, visible_actions};
use module_lockscreen::{LockscreenOverlayContent, render_lockscreen_wallpaper};
use module_startmenu::{BrowserTab, build_quick_look};
use module_widgets::{SkinLayout, export_pgskin, import_rainmeter_ini, import_rainmeter_rmskin};
use parget_core::{
    APP_NAME, COMMUNITY_REGISTRY_REPO, Capability, DEFAULT_IPC_PORT, IpcCommand, IpcResponse,
    IpcServer, LEAD_DEVELOPER, MSIX_IDENTITY, PACKAGE_ID, PALETTE_HOTKEY, PANIC_HOTKEY,
    PROGID_PREFIX, PackageKind, PackageManifest, PaletteEngine, PargetConfig, PowerAction,
    RegistryIndex, RegistryQuery, STUDIO_NAME, SettingSchema, SuiteBundle, UpdateManifest,
    apply_suite_pack, build_package, default_ipc_state_path, export_suite_pack, extract_package,
    inspect_package, sign_manifest, try_send_default, validate_package, verify_manifest_signature,
};
use plugin_host::{CapabilityGrantSet, LoadedPlugin, PluginHost, PluginRuntime};
use rand::rngs::OsRng;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use worker_wallpaper::{
    BUILTIN_SCENES, BUILTIN_SHADERS, DEFAULT_AURORA_WGSL, DepthClockStyle, PlaylistPlayer,
    compare_image_files, extract_palette_from_image, render_depth_clock, render_scene,
    scan_wallpaper_folder,
};

#[derive(Debug, Parser)]
#[command(
    name = "parget",
    version,
    about = "Parget (com.mayank.parget) — 100% Native Rust desktop customization suite CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Show identity, monitors, power state, Recycle Bin, and active profile.
    Status,
    /// Ping a running Parget Hub / daemon over authenticated loopback IPC.
    Ping,
    /// Run a headless Parget loopback IPC daemon serving live CLI automation.
    Daemon {
        /// Loopback port (`0` for ephemeral).
        #[arg(long, default_value_t = DEFAULT_IPC_PORT)]
        port: u16,
    },
    /// Manage live wallpapers.
    Wallpaper {
        #[command(subcommand)]
        action: WallpaperAction,
    },
    /// Procedural time-of-day painted scenes, depth-occluded clock rendering, and palette extraction.
    Scene {
        #[command(subcommand)]
        action: SceneAction,
    },
    /// Snap the active foreground window to a work-area half, quarter, center, or maximized region.
    Snap {
        /// Position (`left`, `right`, `top`, `bottom`, `tl`, `tr`, `bl`, `br`, `max`, `center`, `restore`).
        position: String,
    },
    /// List, focus, or close open top-level desktop windows.
    Windows {
        #[command(subcommand)]
        action: WindowsAction,
    },
    /// Show top running processes sorted by memory usage (Activity Monitor).
    Processes {
        /// Maximum rows to display.
        #[arg(long, default_value_t = 12)]
        limit: usize,
    },
    /// Trigger or preview keyboard-first Power Menu Flyout actions.
    Power {
        /// Action (`lock`, `sleep`, `hibernate`, `restart`, `shutdown`, `sign-out`, `uefi`, `switch-user`).
        action: String,
        /// Simulate safely without invoking OS power state transitions.
        #[arg(long)]
        dry_run: bool,
        /// Explicitly confirm destructive actions (`shutdown`, `restart`, `uefi`, `sign-out`).
        #[arg(long)]
        yes: bool,
    },
    /// Toggle or inspect the Power Menu Flyout and System Indicator Flyouts.
    Flyout {
        #[command(subcommand)]
        action: FlyoutAction,
    },
    /// Toggle Parget's optional custom Start Menu or browse a folder via its quick file browser.
    Startmenu {
        #[command(subcommand)]
        action: StartmenuAction,
    },
    /// Show, hide, or toggle Windows desktop icons (`SysListView32`).
    DesktopIcons {
        /// Mode (`show`, `hide`, `toggle`, `status`).
        mode: String,
    },
    /// Query hardware Caps Lock, Num Lock, and Scroll Lock states.
    LockKeys,
    /// Manage desktop profiles (Work, Gaming, OLED Night, Battery).
    Profile {
        #[command(subcommand)]
        action: ProfileAction,
    },
    /// Inspect, validate, and install `.pg*` bundles.
    Package {
        #[command(subcommand)]
        action: PackageAction,
    },
    /// Convert external skin formats (`.ini` / `.rmskin`) into native Parget `.pgskin` bundle files.
    Convert {
        /// Input external skin file (`.ini` or `.rmskin`).
        input: PathBuf,
        /// Output `.pgskin` path (or directory for multi-skin `.rmskin` archives).
        output: PathBuf,
        /// Optional display name override.
        #[arg(long)]
        name: Option<String>,
    },
    /// Export or apply all-in-one `.pgpack` suite presets/backups.
    Pack {
        #[command(subcommand)]
        action: PackAction,
    },
    /// Query the Flow-Launcher-class fuzzy Command Palette (calculator, unit conversions, bangs, actions).
    Palette {
        /// Search query or math expression.
        query: Vec<String>,
    },
    /// Shorthand for installing a `.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, or `.pgpack`.
    Install {
        /// Path to the `.pg*` bundle.
        file: PathBuf,
    },
    /// Generate sample `.pg*` packages (all 5 extensions).
    Samples {
        #[command(subcommand)]
        action: SamplesAction,
    },
    /// Render a dynamic lockscreen wallpaper PNG with baked clock/weather/agenda text.
    Lockscreen {
        #[command(subcommand)]
        action: LockscreenAction,
    },
    /// Execute a sandboxed `.pgplug` plugin.
    Plugin {
        #[command(subcommand)]
        action: PluginAction,
    },
    /// Browse the Community Registry index.
    Registry {
        #[command(subcommand)]
        action: RegistryAction,
    },
    /// Runtime update-manifest Ed25519 keygen, signing, and verification (not CI code-signing).
    Updater {
        #[command(subcommand)]
        action: UpdaterAction,
    },
    /// Compare two rendered frames (MAE/RMSE/max diff) and optionally save a highlighted diff PNG.
    Compare {
        /// Reference image path.
        reference: PathBuf,
        /// Actual rendered image path.
        actual: PathBuf,
        /// Optional path to write highlighted diff PNG.
        #[arg(long)]
        diff_out: Option<PathBuf>,
        /// Maximum acceptable RMSE before returning exit code 1.
        #[arg(long, default_value_t = 2.0)]
        rmse_threshold: f32,
    },
    /// Manage system fonts (inspect TTF, auto-detect weights, build identity clones, apply/restore).
    Font {
        #[command(subcommand)]
        action: FontAction,
    },
    /// Immediately restore the stock Windows taskbar (`Ctrl+Alt+Shift+R`).
    PanicRestore,
    /// Output live hardware sensor, Recycle Bin, FFT, and backend diagnostics as JSON.
    Diag,
}

#[derive(Debug, Subcommand)]
enum FontAction {
    /// Show OS support, admin status, install state, backups, and active weight slots.
    Status {
        #[arg(long)]
        fonts_dir: Option<PathBuf>,
        #[arg(long)]
        state_dir: Option<PathBuf>,
        #[arg(long)]
        include_regional: bool,
    },
    /// Inspect parsed OpenType/TrueType metadata from a `.ttf` font file.
    Inspect { path: PathBuf },
    /// Auto-detect matching family UI, variable, and monospace weights in a font's folder.
    Detect {
        path: PathBuf,
        #[arg(long)]
        fonts_dir: Option<PathBuf>,
    },
    /// Build a standalone identity-cloned TrueType font (`source` glyphs with `donor` identity/metrics).
    Build {
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        donor: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        no_normalize_metrics: bool,
    },
    /// Verify whether a target `.ttf` matches the authenticity profile of a donor `.ttf`.
    Verify {
        #[arg(long)]
        target: PathBuf,
        #[arg(long)]
        donor: PathBuf,
    },
    /// Validate and preview the full system font replacement plan without writing files.
    Plan {
        #[arg(long)]
        regular: PathBuf,
        #[arg(long)]
        mono: Option<PathBuf>,
        #[arg(long)]
        variable: Option<PathBuf>,
        #[arg(long)]
        fonts_dir: Option<PathBuf>,
    },
    /// Back up originals, compile identity-cloned fonts, and stage/apply them safely.
    Apply {
        #[arg(long)]
        regular: PathBuf,
        #[arg(long)]
        mono: Option<PathBuf>,
        #[arg(long)]
        variable: Option<PathBuf>,
        #[arg(long)]
        include_regional: bool,
        #[arg(long)]
        no_normalize_metrics: bool,
        #[arg(long)]
        no_substitutes: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        fonts_dir: Option<PathBuf>,
        #[arg(long)]
        state_dir: Option<PathBuf>,
    },
    /// Restore backed-up original system fonts and reset `FontSubstitutes`.
    Restore {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        fonts_dir: Option<PathBuf>,
        #[arg(long)]
        state_dir: Option<PathBuf>,
    },
    /// Display the `FontSubstitutes` registry table applied or restored by Parget.
    Substitutes {
        #[arg(long)]
        restore: bool,
        #[arg(long)]
        fonts_dir: Option<PathBuf>,
    },
    /// List curated open-source font families (OFL-1.1 / Apache-2.0) suitable for UI & code.
    Catalog,
}

#[derive(Debug, Subcommand)]
enum WallpaperAction {
    /// Set active wallpaper path/ID in config (and notify running daemon).
    Set {
        path: String,
        #[arg(long)]
        monitor: Option<usize>,
    },
    /// Pause live wallpapers.
    Pause,
    /// Resume live wallpapers.
    Resume,
    /// Advance to the next wallpaper in the configured playlist.
    Next,
    /// Scan a local directory for supported wallpaper assets (`.png`, `.jpg`, `.mp4`, `.wgsl`, `.pgwall`).
    Scan {
        dir: PathBuf,
        #[arg(long, default_value_t = 200)]
        limit: usize,
    },
    /// List all built-in WGSL shader wallpaper presets.
    List,
    /// Save the current OS desktop wallpaper path for safe one-click restore.
    BackupOriginal,
    /// Restore the previously backed-up OS desktop wallpaper path.
    RestoreOriginal,
}

#[derive(Debug, Subcommand)]
enum SceneAction {
    /// List all 12 built-in procedural time-of-day painted scenes.
    List,
    /// Render a scene PNG with optional depth-occluded clock overlay.
    Render {
        id: String,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 17.5)]
        hour: f32,
        #[arg(long, default_value_t = 1280)]
        width: u32,
        #[arg(long, default_value_t = 720)]
        height: u32,
        /// Optional clock time text (e.g., `17:30`).
        #[arg(long)]
        clock: Option<String>,
        /// Clock style (`minimal`, `editorial`, `pill`).
        #[arg(long, default_value = "editorial")]
        style: String,
    },
    /// Extract harmonious accent/surface palette hex colors for a scene at a given hour.
    Palette {
        id: String,
        #[arg(long, default_value_t = 17.5)]
        hour: f32,
    },
}

#[derive(Debug, Subcommand)]
enum WindowsAction {
    /// List open visible top-level desktop windows as JSON.
    List,
    /// Focus a window by its handle value (`hwnd`).
    Focus { hwnd: isize },
    /// Politely close a window (`WM_CLOSE`) by its handle value (`hwnd`).
    Close { hwnd: isize },
}

#[derive(Debug, Subcommand)]
enum FlyoutAction {
    /// Toggle the Power Menu Flyout on the running Hub via IPC.
    Power,
    /// Print current Power Flyout & Indicator Flyout configuration summary as JSON.
    Status,
}

#[derive(Debug, Subcommand)]
enum StartmenuAction {
    /// Toggle the custom Start Menu overlay on the running Hub via IPC.
    Toggle,
    /// List entries or peek archive contents using the fast bounded Quick File Browser.
    Browse {
        path: PathBuf,
        #[arg(long)]
        show_hidden: bool,
        #[arg(long)]
        preview: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ProfileAction {
    /// List configured profiles.
    List,
    /// Load and persist a named profile (and notify running daemon).
    Load { id: String },
}

#[derive(Debug, Subcommand)]
enum PackageAction {
    /// Inspect a `.pg*` archive without extracting.
    Inspect { file: PathBuf },
    /// Validate a `.pg*` archive structure, paths, and manifest.
    Validate { file: PathBuf },
    /// List `.pg*` ProgID file associations.
    Associations,
}

#[derive(Debug, Subcommand)]
enum PackAction {
    /// Export current config, theme, default skin, and Aurora shader into a `.pgpack`.
    Export {
        output: PathBuf,
        #[arg(long, default_value = "My Parget Suite")]
        name: String,
    },
    /// Apply a `.pgpack` suite preset into Parget config.
    Apply { file: PathBuf },
}

#[derive(Debug, Subcommand)]
enum SamplesAction {
    /// Write sample `.pgskin`, `.pgwall`, `.pgtheme`, `.pgplug`, and `.pgpack` archives.
    Generate { out_dir: PathBuf },
}

#[derive(Debug, Subcommand)]
enum LockscreenAction {
    /// Render a dynamic lockscreen PNG wallpaper.
    Render {
        output: PathBuf,
        #[arg(long, default_value_t = 1920)]
        width: u32,
        #[arg(long, default_value_t = 1080)]
        height: u32,
    },
}

#[derive(Debug, Subcommand)]
enum PluginAction {
    /// Execute a `.pgplug` package inside the capability-gated sandbox.
    Run {
        file: PathBuf,
        /// Grant read_sensors capability.
        #[arg(long)]
        grant_sensors: bool,
        /// Grant audio_fft capability.
        #[arg(long)]
        grant_fft: bool,
    },
}

#[derive(Debug, Subcommand)]
enum RegistryAction {
    /// Search the starter Community Registry index.
    List {
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        kind: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum UpdaterAction {
    /// Generate an Ed25519 keypair for runtime update manifests.
    Keygen,
    /// Sign an `update-manifest.json` file with a hex private key.
    Sign {
        manifest: PathBuf,
        secret_hex: String,
    },
    /// Verify an `update-manifest.json` file with a hex public key.
    Verify {
        manifest: PathBuf,
        public_hex: String,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let cfg_path = PargetConfig::default_config_path();
    let mut cfg = PargetConfig::load_from_path(&cfg_path).unwrap_or_default();

    match cli.command {
        Commands::Status => {
            let status = serde_json::json!({
                "app": APP_NAME,
                "studio": STUDIO_NAME,
                "lead_developer": LEAD_DEVELOPER,
                "package_id": PACKAGE_ID,
                "msix_identity": MSIX_IDENTITY,
                "progid_prefix": PROGID_PREFIX,
                "registry": COMMUNITY_REGISTRY_REPO,
                "panic_hotkey": PANIC_HOTKEY,
                "palette_hotkey": PALETTE_HOTKEY,
                "active_profile": cfg.active_profile,
                "safe_mode": win_bridge::is_safe_mode_requested(),
                "monitors": win_bridge::enumerate_monitors().unwrap_or_default(),
                "power": win_bridge::query_power_status().ok(),
                "recycle_bin": win_bridge::query_recycle_bin().ok(),
                "builtin_shaders": BUILTIN_SHADERS.len(),
                "backend": worker_wallpaper::probe_backend(false, true),
            });
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
        Commands::Ping => match try_send_default(IpcCommand::Ping) {
            Some(resp) => println!("{}", serde_json::to_string_pretty(&resp)?),
            None => {
                eprintln!("No running Parget Hub / daemon IPC session found.");
                std::process::exit(1);
            }
        },
        Commands::Daemon { port } => {
            let state_path = default_ipc_state_path();
            let shared_cfg = Arc::new(Mutex::new(cfg.clone()));
            let cfg_path_clone = cfg_path.clone();
            let server = IpcServer::start(port, state_path.clone(), move |cmd| {
                let Ok(mut guard) = shared_cfg.lock() else {
                    return IpcResponse::Error {
                        message: "config lock poisoned".to_string(),
                    };
                };
                match cmd {
                    IpcCommand::Ping => IpcResponse::Ok {
                        message: "pong".to_string(),
                        data: Some(serde_json::json!({
                            "package_id": PACKAGE_ID,
                            "active_profile": guard.active_profile,
                        })),
                    },
                    IpcCommand::WallpaperSet { path, monitor } => {
                        if let Some(m) = monitor {
                            guard
                                .wallpaper
                                .monitor_assignments
                                .insert(format!("DISPLAY{m}"), path.clone());
                        } else {
                            guard.wallpaper.active_wallpaper = Some(path.clone());
                        }
                        guard.wallpaper.enabled = true;
                        let _ = guard.save_to_path(&cfg_path_clone);
                        IpcResponse::Ok {
                            message: format!("wallpaper set to {path}"),
                            data: None,
                        }
                    }
                    IpcCommand::WallpaperPause => {
                        guard.wallpaper.enabled = false;
                        let _ = guard.save_to_path(&cfg_path_clone);
                        IpcResponse::Ok {
                            message: "wallpaper paused".to_string(),
                            data: None,
                        }
                    }
                    IpcCommand::WallpaperResume => {
                        guard.wallpaper.enabled = true;
                        let _ = guard.save_to_path(&cfg_path_clone);
                        IpcResponse::Ok {
                            message: "wallpaper resumed".to_string(),
                            data: None,
                        }
                    }
                    IpcCommand::WallpaperNext => {
                        let mut player = PlaylistPlayer::new(0x5041_5247);
                        if let Some(next_id) = player.next(&guard.wallpaper.playlist) {
                            guard.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                            guard.wallpaper.enabled = true;
                            let _ = guard.save_to_path(&cfg_path_clone);
                            IpcResponse::Ok {
                                message: format!("next wallpaper '{next_id}'"),
                                data: None,
                            }
                        } else {
                            IpcResponse::Ok {
                                message: "playlist empty".to_string(),
                                data: None,
                            }
                        }
                    }
                    IpcCommand::WallpaperMuteToggle => {
                        guard.wallpaper.mute_audio = !guard.wallpaper.mute_audio;
                        let muted = guard.wallpaper.mute_audio;
                        let _ = guard.save_to_path(&cfg_path_clone);
                        IpcResponse::Ok {
                            message: format!("wallpaper mute_audio = {muted}"),
                            data: Some(serde_json::json!({ "muted": muted })),
                        }
                    }
                    IpcCommand::ToggleDesktopIcons => {
                        let next = !win_bridge::are_desktop_icons_visible();
                        let _ = win_bridge::set_desktop_icons_visible(next);
                        guard.dock.hide_desktop_icons = !next;
                        let _ = guard.save_to_path(&cfg_path_clone);
                        IpcResponse::Ok {
                            message: format!("desktop icons visible = {next}"),
                            data: Some(serde_json::json!({ "visible": next })),
                        }
                    }
                    IpcCommand::PowerFlyoutToggle => IpcResponse::Ok {
                        message: "power flyout toggle queued".to_string(),
                        data: None,
                    },
                    IpcCommand::StartMenuToggle => IpcResponse::Ok {
                        message: "start menu toggle queued".to_string(),
                        data: None,
                    },
                    IpcCommand::ProfileLoad { id } => match guard.apply_profile(&id) {
                        Ok(p) => {
                            let _ = guard.save_to_path(&cfg_path_clone);
                            IpcResponse::Ok {
                                message: format!("loaded profile {}", p.id),
                                data: None,
                            }
                        }
                        Err(e) => IpcResponse::Error {
                            message: e.to_string(),
                        },
                    },
                    IpcCommand::PanicRestoreTaskbar => {
                        let _ = win_bridge::restore_stock_taskbar_raw();
                        let _ = win_bridge::release_appbar();
                        IpcResponse::Ok {
                            message: "stock taskbar restored".to_string(),
                            data: None,
                        }
                    }
                    IpcCommand::Diagnostics => IpcResponse::Ok {
                        message: "ok".to_string(),
                        data: Some(serde_json::json!({
                            "active_profile": guard.active_profile,
                            "wallpaper_enabled": guard.wallpaper.enabled,
                        })),
                    },
                    other => IpcResponse::Ok {
                        message: format!("accepted {other:?}"),
                        data: None,
                    },
                }
            })?;
            println!(
                "Parget IPC daemon listening on {} (state: {})",
                server.local_addr(),
                state_path.display()
            );
            std::thread::park();
        }
        Commands::Wallpaper { action } => match action {
            WallpaperAction::Set { path, monitor } => {
                if let Some(m) = monitor {
                    cfg.wallpaper
                        .monitor_assignments
                        .insert(format!("DISPLAY{m}"), path.clone());
                } else {
                    cfg.wallpaper.active_wallpaper = Some(path.clone());
                }
                cfg.wallpaper.enabled = true;
                cfg.save_to_path(&cfg_path)?;
                let live = try_send_default(IpcCommand::WallpaperSet {
                    path: path.clone(),
                    monitor,
                })
                .is_some();
                println!("Set wallpaper to '{path}' (monitor: {monitor:?}, live_ipc: {live})");
            }
            WallpaperAction::Pause => {
                cfg.wallpaper.enabled = false;
                cfg.save_to_path(&cfg_path)?;
                let _ = try_send_default(IpcCommand::WallpaperPause);
                println!("Live wallpaper paused.");
            }
            WallpaperAction::Resume => {
                cfg.wallpaper.enabled = true;
                cfg.save_to_path(&cfg_path)?;
                let _ = try_send_default(IpcCommand::WallpaperResume);
                println!("Live wallpaper resumed.");
            }
            WallpaperAction::Next => {
                let mut player = PlaylistPlayer::new(0x5041_5247);
                if let Some(current) = cfg.wallpaper.active_wallpaper.as_deref()
                    && let Some(pos) = cfg
                        .wallpaper
                        .playlist
                        .items
                        .iter()
                        .position(|id| current.ends_with(id))
                {
                    player.index = pos;
                }
                if let Some(next_id) = player.next(&cfg.wallpaper.playlist) {
                    cfg.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                    cfg.wallpaper.enabled = true;
                    cfg.save_to_path(&cfg_path)?;
                    let live = try_send_default(IpcCommand::WallpaperSet {
                        path: next_id.clone(),
                        monitor: None,
                    })
                    .is_some();
                    println!("Switched to next playlist wallpaper '{next_id}' (live_ipc: {live}).");
                } else {
                    println!("Wallpaper playlist is empty.");
                }
            }
            WallpaperAction::Scan { dir, limit } => {
                let entries = scan_wallpaper_folder(&dir, limit);
                println!("{}", serde_json::to_string_pretty(&entries)?);
            }
            WallpaperAction::List => {
                for s in BUILTIN_SHADERS {
                    println!("{:<18} {} — {}", s.id, s.name, s.description);
                }
            }
            WallpaperAction::BackupOriginal => {
                let current = win_bridge::get_desktop_wallpaper_path()?;
                if current.trim().is_empty() {
                    println!("No active OS desktop wallpaper path reported on this platform.");
                } else {
                    cfg.ambient_scenes.original_wallpaper_backup = Some(current.clone());
                    cfg.save_to_path(&cfg_path)?;
                    println!("Backed up original wallpaper: {current}");
                }
            }
            WallpaperAction::RestoreOriginal => {
                if let Some(orig) = cfg.ambient_scenes.original_wallpaper_backup.clone() {
                    win_bridge::set_desktop_wallpaper_path(&orig)?;
                    let _ = try_send_default(IpcCommand::WallpaperRestoreOriginal);
                    println!("Restored original wallpaper: {orig}");
                } else {
                    println!("No original wallpaper backup saved.");
                }
            }
        },
        Commands::Scene { action } => match action {
            SceneAction::List => {
                for s in BUILTIN_SCENES {
                    println!("{:<18} {} — {}", s.id, s.name, s.subtitle);
                }
            }
            SceneAction::Render {
                id,
                out,
                hour,
                width,
                height,
                clock,
                style,
            } => {
                let desc = worker_wallpaper::find_scene(&id)
                    .ok_or_else(|| format!("Unknown scene '{id}'"))?;
                let rendered = render_scene(desc.id, width, height, hour);
                let img = if let Some(time_text) = clock {
                    let clock_style = match style.trim().to_ascii_lowercase().as_str() {
                        "minimal" => DepthClockStyle::Minimal,
                        "pill" | "glass-pill" => DepthClockStyle::GlassPill,
                        _ => DepthClockStyle::EditorialTall,
                    };
                    render_depth_clock(
                        &rendered,
                        &time_text,
                        None,
                        clock_style,
                        true,
                        f32::from(desc.clock_y_permille) / 1000.0,
                        0.92,
                    )
                } else {
                    rendered.image
                };
                if let Some(parent) = out.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                img.save(&out)?;
                let pal = extract_palette_from_image(&img);
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "scene": desc.id,
                        "hour": hour,
                        "output": out,
                        "width": img.width(),
                        "height": img.height(),
                        "palette": pal,
                    }))?
                );
            }
            SceneAction::Palette { id, hour } => {
                let desc = worker_wallpaper::find_scene(&id)
                    .ok_or_else(|| format!("Unknown scene '{id}'"))?;
                let rendered = render_scene(desc.id, 160, 90, hour);
                let pal = extract_palette_from_image(&rendered.image);
                println!("{}", serde_json::to_string_pretty(&pal)?);
            }
        },
        Commands::Snap { position } => {
            let pos = match position.trim().to_ascii_lowercase().as_str() {
                "left" | "left-half" => win_bridge::WindowSnapPosition::LeftHalf,
                "right" | "right-half" => win_bridge::WindowSnapPosition::RightHalf,
                "top" | "top-half" => win_bridge::WindowSnapPosition::TopHalf,
                "bottom" | "bottom-half" => win_bridge::WindowSnapPosition::BottomHalf,
                "tl" | "top-left" => win_bridge::WindowSnapPosition::TopLeftQuarter,
                "tr" | "top-right" => win_bridge::WindowSnapPosition::TopRightQuarter,
                "bl" | "bottom-left" => win_bridge::WindowSnapPosition::BottomLeftQuarter,
                "br" | "bottom-right" => win_bridge::WindowSnapPosition::BottomRightQuarter,
                "max" | "maximize" | "fill" => win_bridge::WindowSnapPosition::Maximize,
                "center" => win_bridge::WindowSnapPosition::Center,
                "restore" => win_bridge::WindowSnapPosition::Restore,
                other => return Err(format!("Unknown snap position '{other}'").into()),
            };
            let rect = win_bridge::snap_foreground_window(
                pos,
                cfg.window_tiling.gap_px,
                cfg.window_tiling.outer_margin_px,
            )?;
            let _ = try_send_default(IpcCommand::WindowSnap {
                position: position.clone(),
            });
            println!("{}", serde_json::to_string_pretty(&rect)?);
        }
        Commands::Windows { action } => match action {
            WindowsAction::List => {
                let list = win_bridge::list_open_windows()?;
                println!("{}", serde_json::to_string_pretty(&list)?);
            }
            WindowsAction::Focus { hwnd } => {
                win_bridge::focus_window(hwnd)?;
                println!("Focused window {hwnd}.");
            }
            WindowsAction::Close { hwnd } => {
                win_bridge::close_window(hwnd)?;
                println!("Sent WM_CLOSE to window {hwnd}.");
            }
        },
        Commands::Processes { limit } => {
            let mut collector = SensorCollector::new(8);
            let procs = collector.top_processes(limit);
            println!("{}", serde_json::to_string_pretty(&procs)?);
        }
        Commands::Power {
            action,
            dry_run,
            yes,
        } => {
            let parsed = match action.trim().to_ascii_lowercase().as_str() {
                "lock" => PowerAction::Lock,
                "sleep" => PowerAction::Sleep,
                "hibernate" => PowerAction::Hibernate,
                "restart" | "reboot" => PowerAction::Restart,
                "shutdown" | "poweroff" => PowerAction::Shutdown,
                "sign-out" | "signout" | "logout" => PowerAction::SignOut,
                "uefi" | "bios" | "restart-to-uefi" => PowerAction::RestartToUefi,
                "switch-user" | "switch" => PowerAction::SwitchUser,
                other => return Err(format!("Unknown power action '{other}'").into()),
            };
            if parsed.is_destructive() && !dry_run && !yes {
                return Err(format!(
                    "Action '{}' is destructive. Re-run with --yes to execute or --dry-run to preview.",
                    parsed.label()
                )
                .into());
            }
            if dry_run || cfg.power_flyout.preview_only {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "action": parsed.label(),
                        "dry_run": true,
                        "preview_only": cfg.power_flyout.preview_only,
                        "executed": false,
                    }))?
                );
            } else {
                win_bridge::execute_power_action(to_bridge_kind(parsed))?;
                println!("Executed power action '{}'.", parsed.label());
            }
        }
        Commands::Flyout { action } => match action {
            FlyoutAction::Power => {
                let live = try_send_default(IpcCommand::PowerFlyoutToggle).is_some();
                println!("Power flyout toggle sent (live_ipc: {live}).");
            }
            FlyoutAction::Status => {
                let alpha = compute_surface_alpha(
                    cfg.power_flyout.transparency,
                    cfg.power_flyout.blur_enabled,
                    cfg.accessibility.high_contrast,
                );
                let visible: Vec<_> = visible_actions(&cfg.power_flyout)
                    .into_iter()
                    .map(PowerAction::label)
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "power_flyout": {
                            "enabled": cfg.power_flyout.enabled,
                            "shortcut": cfg.power_flyout.shortcut,
                            "position": cfg.power_flyout.position,
                            "layout": cfg.power_flyout.layout,
                            "keep_loaded": cfg.power_flyout.keep_loaded,
                            "preview_only": cfg.power_flyout.preview_only,
                            "computed_surface_alpha": alpha,
                            "visible_actions": visible,
                        },
                        "indicator_flyouts": cfg.indicator_flyouts,
                    }))?
                );
            }
        },
        Commands::Startmenu { action } => match action {
            StartmenuAction::Toggle => {
                let live = try_send_default(IpcCommand::StartMenuToggle).is_some();
                println!("Start menu toggle sent (live_ipc: {live}).");
            }
            StartmenuAction::Browse {
                path,
                show_hidden,
                preview,
            } => {
                if preview {
                    let ql = build_quick_look(&path);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "title": ql.title,
                            "badge": ql.badge,
                            "size": ql.size_label,
                            "snippet": ql.snippet,
                        }))?
                    );
                } else {
                    let tab = BrowserTab::open(path, show_hidden);
                    if let Some(err) = tab.last_error {
                        return Err(err.into());
                    }
                    println!("{}", serde_json::to_string_pretty(&tab.entries)?);
                }
            }
        },
        Commands::DesktopIcons { mode } => match mode.trim().to_ascii_lowercase().as_str() {
            "show" => {
                win_bridge::set_desktop_icons_visible(true)?;
                cfg.dock.hide_desktop_icons = false;
                cfg.save_to_path(&cfg_path)?;
                println!("Desktop icons visible: true");
            }
            "hide" => {
                win_bridge::set_desktop_icons_visible(false)?;
                cfg.dock.hide_desktop_icons = true;
                cfg.save_to_path(&cfg_path)?;
                println!("Desktop icons visible: false");
            }
            "toggle" => {
                let next = !win_bridge::are_desktop_icons_visible();
                win_bridge::set_desktop_icons_visible(next)?;
                cfg.dock.hide_desktop_icons = !next;
                cfg.save_to_path(&cfg_path)?;
                let _ = try_send_default(IpcCommand::ToggleDesktopIcons);
                println!("Desktop icons visible: {next}");
            }
            "status" => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "visible": win_bridge::are_desktop_icons_visible(),
                    }))?
                );
            }
            other => {
                return Err(format!("Unknown mode '{other}' (use show/hide/toggle/status)").into());
            }
        },
        Commands::LockKeys => {
            let state = win_bridge::query_lock_keys()?;
            println!("{}", serde_json::to_string_pretty(&state)?);
        }
        Commands::Profile { action } => match action {
            ProfileAction::List => {
                for p in &cfg.profiles {
                    let marker = if p.id == cfg.active_profile { "*" } else { " " };
                    println!("{marker} {:<12} {} — {}", p.id, p.name, p.description);
                }
            }
            ProfileAction::Load { id } => {
                let p = cfg.apply_profile(&id)?;
                cfg.save_to_path(&cfg_path)?;
                let live = try_send_default(IpcCommand::ProfileLoad { id: p.id.clone() }).is_some();
                println!("Loaded profile '{}' ({}, live_ipc: {live})", p.name, p.id);
            }
        },
        Commands::Package { action } => match action {
            PackageAction::Inspect { file } => {
                let info = inspect_package(&file)?;
                println!("{}", serde_json::to_string_pretty(&info)?);
            }
            PackageAction::Validate { file } => {
                let report = validate_package(&file);
                println!("{}", serde_json::to_string_pretty(&report)?);
                if !report.valid {
                    std::process::exit(1);
                }
            }
            PackageAction::Associations => {
                let specs = win_bridge::pg_file_associations();
                println!("{}", serde_json::to_string_pretty(&specs)?);
            }
        },
        Commands::Convert {
            input,
            output,
            name,
        } => {
            let is_rmskin = input
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("rmskin"));
            if is_rmskin {
                let imported = import_rainmeter_rmskin(&input)?;
                let out_dir = if output.extension().is_some() {
                    output
                        .parent()
                        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
                } else {
                    output.clone()
                };
                fs::create_dir_all(&out_dir)?;
                for (idx, (layout, report)) in imported.iter().enumerate() {
                    let slug = layout.name.to_ascii_lowercase().replace(' ', "-");
                    let dest = out_dir.join(format!("{slug}.pgskin"));
                    let id = format!("converted.{slug}-{idx}");
                    export_pgskin(&dest, &id, "1.0.0", layout)?;
                    println!(
                        "Converted '{}' ({} measures, {} meters) -> {}",
                        layout.name,
                        report.measures_parsed,
                        report.meters_converted,
                        dest.display()
                    );
                }
                if imported.is_empty() {
                    println!("No convertible skin .ini entries found in archive.");
                } else {
                    println!(
                        "Parget runs native .pg* bundles only. Install any converted file with: parget install <file.pgskin>"
                    );
                }
            } else {
                let ini = fs::read_to_string(&input)?;
                let skin_name = name.unwrap_or_else(|| {
                    input
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Converted Skin")
                        .to_string()
                });
                let (layout, report) = import_rainmeter_ini(&skin_name, &ini);
                let id = format!(
                    "converted.{}",
                    skin_name.to_ascii_lowercase().replace(' ', "-")
                );
                export_pgskin(&output, &id, "1.0.0", &layout)?;
                println!(
                    "Converted {} measures & {} meters -> {}",
                    report.measures_parsed,
                    report.meters_converted,
                    output.display()
                );
                println!(
                    "Parget runs native .pg* bundles only. Install with: parget install {}",
                    output.display()
                );
                for w in report.warnings {
                    eprintln!("warning: {w}");
                }
            }
        }
        Commands::Pack { action } => match action {
            PackAction::Export { output, name } => {
                let skin_toml = toml::to_string_pretty(&SkinLayout::core_system_pulse())?;
                export_suite_pack(
                    &output,
                    &SuiteBundle {
                        id: "custom.suite-backup",
                        name: &name,
                        version: "1.0.0",
                        author: LEAD_DEVELOPER,
                        description: "All-in-one Parget suite backup",
                        config: &cfg,
                        skin_toml: Some(&skin_toml),
                        shader_wgsl: Some(DEFAULT_AURORA_WGSL),
                        tags: vec!["backup".to_string(), "suite".to_string()],
                    },
                )?;
                println!("Exported suite preset -> {}", output.display());
            }
            PackAction::Apply { file } => {
                let dest = PargetConfig::default_data_dir().join("active-suite");
                let applied = apply_suite_pack(&file, &dest)?;
                applied.config.save_to_path(&cfg_path)?;
                println!(
                    "Applied suite '{}' (skin: {}, shader: {})",
                    applied.name, applied.has_skin, applied.has_shader
                );
            }
        },
        Commands::Palette { query } => {
            let q = query.join(" ");
            if let Ok(val) = eval_expression(&q, &HashMap::new()) {
                println!("= {val}");
            }
            let engine = PaletteEngine::with_defaults();
            let hits = engine.search(&q, 8);
            println!("{}", serde_json::to_string_pretty(&hits)?);
        }
        Commands::Install { file } => {
            let report = validate_package(&file);
            if !report.valid {
                eprintln!("Package validation failed: {:?}", report.errors);
                std::process::exit(1);
            }
            let info = inspect_package(&file)?;
            let dest = PargetConfig::default_data_dir()
                .join(info.manifest.kind.extension())
                .join(&info.manifest.id);
            extract_package(&file, &dest)?;
            println!(
                "Installed {} {} ({}) -> {}",
                info.manifest.name,
                info.manifest.version,
                info.manifest.kind,
                dest.display()
            );
        }
        Commands::Samples {
            action: SamplesAction::Generate { out_dir },
        } => {
            generate_all_samples(&out_dir)?;
            println!(
                "Generated all 5 sample .pg* packages in {}",
                out_dir.display()
            );
        }
        Commands::Lockscreen {
            action:
                LockscreenAction::Render {
                    output,
                    width,
                    height,
                },
        } => {
            render_lockscreen_wallpaper(
                &output,
                width,
                height,
                &cfg.lockscreen,
                &LockscreenOverlayContent::default(),
            )?;
            println!("Rendered lockscreen wallpaper to {}", output.display());
        }
        Commands::Plugin {
            action:
                PluginAction::Run {
                    file,
                    grant_sensors,
                    grant_fft,
                },
        } => {
            let tmp = std::env::temp_dir().join("parget_plugin_run");
            let _ = fs::remove_dir_all(&tmp);
            let info = extract_package(&file, &tmp)?;
            let payload = fs::read(tmp.join(&info.manifest.entry))?;
            let runtime = if info.manifest.entry.ends_with(".rhai") {
                PluginRuntime::Rhai
            } else {
                PluginRuntime::Wasm
            };
            let mut grants = CapabilityGrantSet::default();
            if grant_sensors {
                grants.grant(Capability::ReadSensors);
            }
            if grant_fft {
                grants.grant(Capability::AudioFft);
            }
            let mut host = PluginHost::new();
            host.register(LoadedPlugin {
                manifest: info.manifest.clone(),
                runtime,
                payload,
                grants,
                enabled: true,
            });
            let mut collector = SensorCollector::new(8);
            let snap = collector.refresh().clone();
            let out = host.execute(&info.manifest.id, &snap, 0.42)?;
            println!("{}", serde_json::to_string_pretty(&out)?);
            let _ = fs::remove_dir_all(&tmp);
        }
        Commands::Registry {
            action: RegistryAction::List { query, kind },
        } => {
            let index = RegistryIndex::starter_index();
            let q = RegistryQuery {
                text: query.unwrap_or_default(),
                kind: kind.as_deref().and_then(PackageKind::from_extension),
                ..RegistryQuery::default()
            };
            println!("{}", serde_json::to_string_pretty(&index.search(&q))?);
        }
        Commands::Updater { action } => match action {
            UpdaterAction::Keygen => {
                let key = SigningKey::generate(&mut OsRng);
                let out = serde_json::json!({
                    "secret_hex": hex::encode(key.to_bytes()),
                    "public_hex": hex::encode(key.verifying_key().to_bytes()),
                });
                println!("{}", serde_json::to_string_pretty(&out)?);
            }
            UpdaterAction::Sign {
                manifest,
                secret_hex,
            } => {
                let bytes = hex::decode(secret_hex.trim())?;
                let arr: [u8; 32] = bytes
                    .try_into()
                    .map_err(|_| "secret_hex must be 32 bytes (64 hex chars)")?;
                let key = SigningKey::from_bytes(&arr);
                let mut m: UpdateManifest = serde_json::from_str(&fs::read_to_string(&manifest)?)?;
                sign_manifest(&mut m, &key)?;
                fs::write(&manifest, serde_json::to_string_pretty(&m)?)?;
                println!("Signed update manifest {}", manifest.display());
            }
            UpdaterAction::Verify {
                manifest,
                public_hex,
            } => {
                let m: UpdateManifest = serde_json::from_str(&fs::read_to_string(&manifest)?)?;
                verify_manifest_signature(&m, &public_hex)?;
                println!("Update manifest signature VALID for v{}", m.version);
            }
        },
        Commands::Compare {
            reference,
            actual,
            diff_out,
            rmse_threshold,
        } => {
            let report =
                compare_image_files(&reference, &actual, diff_out.as_deref(), rmse_threshold)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            if !report.passed {
                std::process::exit(1);
            }
        }
        Commands::Font { action } => {
            handle_font_command(action)?;
        }
        Commands::PanicRestore => {
            let _ = try_send_default(IpcCommand::PanicRestoreTaskbar);
            win_bridge::restore_stock_taskbar_raw()?;
            let _ = win_bridge::release_appbar();
            println!("Stock Windows taskbar restored.");
        }
        Commands::Diag => {
            let mut collector = SensorCollector::new(16);
            let sensors = collector.refresh().clone();
            let mut fft = AudioSpectrumAnalyzer::new(512, 16, 48_000.0);
            let frame = fft.analyze(&generate_demo_samples(512, 0.25, 48_000.0));
            let diag = serde_json::json!({
                "package_id": PACKAGE_ID,
                "msix_identity": MSIX_IDENTITY,
                "sensors": sensors,
                "recycle_bin": win_bridge::query_recycle_bin().ok(),
                "fft_preview": frame,
                "builtin_shaders": BUILTIN_SHADERS.len(),
                "backend": worker_wallpaper::probe_backend(false, true),
                "monitors": win_bridge::enumerate_monitors().unwrap_or_default(),
            });
            println!("{}", serde_json::to_string_pretty(&diag)?);
        }
    }

    Ok(())
}

fn generate_all_samples(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(out_dir)?;

    // 1. .pgskin
    let skin_path = out_dir.join("system-pulse.pgskin");
    export_pgskin(
        &skin_path,
        "core.system-pulse",
        "1.0.0",
        &SkinLayout::core_system_pulse(),
    )?;

    // 2. .pgwall
    let wall_manifest = PackageManifest {
        kind: PackageKind::Wall,
        id: "core.aurora-mesh".to_string(),
        name: "Aurora Mesh".to_string(),
        version: "1.0.0".to_string(),
        author: LEAD_DEVELOPER.to_string(),
        description: "Audio-reactive WGSL Aurora shader wallpaper".to_string(),
        license: "MIT".to_string(),
        entry: "shader.wgsl".to_string(),
        preview: None,
        min_parget_version: Some("0.1.0".to_string()),
        capabilities: vec![Capability::AudioFft],
        settings: vec![SettingSchema::Slider {
            key: "speed".to_string(),
            label: "Flow Speed".to_string(),
            min: 0.2,
            max: 3.0,
            default: 1.0,
        }],
        tags: vec!["shader".to_string(), "wgsl".to_string(), "oled".to_string()],
    };
    let mut wall_files = BTreeMap::new();
    wall_files.insert(
        "shader.wgsl".to_string(),
        DEFAULT_AURORA_WGSL.as_bytes().to_vec(),
    );
    build_package(
        &out_dir.join("aurora-mesh.pgwall"),
        &wall_manifest,
        &wall_files,
    )?;

    // 3. .pgtheme
    let theme_cfg = parget_core::ThemeConfig::default();
    let theme_manifest = PackageManifest {
        kind: PackageKind::Theme,
        id: "core.obsidian-sky".to_string(),
        name: "Obsidian Sky".to_string(),
        version: "1.0.0".to_string(),
        author: STUDIO_NAME.to_string(),
        description: "Default dark Acrylic theme tokens for Parget".to_string(),
        license: "MIT".to_string(),
        entry: "theme.toml".to_string(),
        preview: None,
        min_parget_version: Some("0.1.0".to_string()),
        capabilities: vec![],
        settings: vec![],
        tags: vec!["dark".to_string(), "acrylic".to_string()],
    };
    let mut theme_files = BTreeMap::new();
    theme_files.insert(
        "theme.toml".to_string(),
        toml::to_string_pretty(&theme_cfg)?.into_bytes(),
    );
    build_package(
        &out_dir.join("obsidian-sky.pgtheme"),
        &theme_manifest,
        &theme_files,
    )?;

    // 4. .pgplug
    let rhai_src = r##"
let cpu = get_cpu();
let ram = get_ram();
ui_badge("Focus Companion", "#38BDF8");
ui_progress("CPU", cpu / 100.0, "#38BDF8");
ui_progress("RAM", ram / 100.0, "#818CF8");
"##;
    let plug_manifest = PackageManifest {
        kind: PackageKind::Plug,
        id: "core.focus-companion".to_string(),
        name: "Focus Companion".to_string(),
        version: "1.0.0".to_string(),
        author: LEAD_DEVELOPER.to_string(),
        description: "Sandboxed Rhai status plugin".to_string(),
        license: "MIT".to_string(),
        entry: "plugin.rhai".to_string(),
        preview: None,
        min_parget_version: Some("0.1.0".to_string()),
        capabilities: vec![Capability::ReadSensors],
        settings: vec![],
        tags: vec!["rhai".to_string(), "productivity".to_string()],
    };
    let mut plug_files = BTreeMap::new();
    plug_files.insert("plugin.rhai".to_string(), rhai_src.as_bytes().to_vec());
    build_package(
        &out_dir.join("focus-companion.pgplug"),
        &plug_manifest,
        &plug_files,
    )?;

    // 5. .pgpack
    let cfg = PargetConfig::default();
    let skin_toml = toml::to_string_pretty(&SkinLayout::core_system_pulse())?;
    export_suite_pack(
        &out_dir.join("creator-desk.pgpack"),
        &SuiteBundle {
            id: "core.creator-desk",
            name: "Creator Desk Preset",
            version: "1.0.0",
            author: LEAD_DEVELOPER,
            description: "All-in-one suite preset bundling Obsidian Sky, Aurora Mesh, and System Pulse",
            config: &cfg,
            skin_toml: Some(&skin_toml),
            shader_wgsl: Some(DEFAULT_AURORA_WGSL),
            tags: vec!["bundle".to_string(), "preset".to_string()],
        },
    )?;

    Ok(())
}

fn make_font_workflow(
    fonts_dir: Option<PathBuf>,
    state_dir: Option<PathBuf>,
) -> module_fonts::FontWorkflow {
    let default = module_fonts::FontRuntimePaths::discover();
    let paths = module_fonts::FontRuntimePaths::from_roots(
        fonts_dir.unwrap_or(default.fonts_dir),
        state_dir.unwrap_or_else(|| {
            default
                .state_path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or(default.backup_dir)
        }),
    );
    module_fonts::FontWorkflow::new(paths)
}

fn handle_font_command(action: FontAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        FontAction::Status {
            fonts_dir,
            state_dir,
            include_regional,
        } => {
            let wf = make_font_workflow(fonts_dir, state_dir);
            let report = wf.collect_preflight(include_regional);
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        FontAction::Inspect { path } => {
            let meta = module_fonts::inspect_font(&path)?;
            println!("{}", serde_json::to_string_pretty(&meta)?);
        }
        FontAction::Detect { path, fonts_dir } => {
            let wf = make_font_workflow(fonts_dir, None);
            let weights = wf.system_weights();
            let mut sel = module_fonts::FontSelection::default();
            let meta = sel.set_primary_font(&path, &weights)?;
            let summary = module_fonts::validate_selection(&sel, &weights);
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "primary": meta.full_name,
                    "family": meta.family_name,
                    "ok": summary.ok(),
                    "errors": summary.errors,
                    "warnings": summary.warnings,
                    "entries": summary.entries,
                }))?
            );
        }
        FontAction::Build {
            source,
            donor,
            output,
            no_normalize_metrics,
        } => {
            let built =
                module_fonts::build_system_font(&source, &donor, &output, !no_normalize_metrics)?;
            let meta = module_fonts::inspect_font(&built)?;
            println!(
                "Built identity-cloned font '{}' (family='{}', upm={}, hhea={:?}/{:?}/{:?}, dsig={}, stat={})",
                built.display(),
                meta.family_name,
                meta.units_per_em,
                meta.hhea_ascent,
                meta.hhea_descent,
                meta.hhea_line_gap,
                meta.has_dsig,
                meta.has_stat
            );
        }
        FontAction::Verify { target, donor } => {
            let donor_meta = module_fonts::inspect_font(&donor)?;
            let spec = module_fonts::AuthenticitySpec::from_metadata(&donor_meta);
            let authentic = module_fonts::is_authentic_font(&target, &spec);
            let target_meta = module_fonts::inspect_font(&target)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "authentic_match": authentic,
                    "target_family": target_meta.family_name,
                    "donor_family": donor_meta.family_name,
                    "target_weight": target_meta.weight_class,
                    "donor_weight": donor_meta.weight_class,
                    "target_glyphs": target_meta.num_glyphs,
                    "donor_glyphs": donor_meta.num_glyphs,
                }))?
            );
            if !authentic {
                std::process::exit(1);
            }
        }
        FontAction::Plan {
            regular,
            mono,
            variable,
            fonts_dir,
        } => {
            let wf = make_font_workflow(fonts_dir, None);
            let weights = wf.system_weights();
            let mut sel = module_fonts::FontSelection::default();
            sel.set_primary_font(&regular, &weights)?;
            if let Some(m) = mono {
                sel.set_slot_override("consolas_regular", &m)?;
            }
            if let Some(v) = variable {
                sel.set_slot_override("variable", &v)?;
            }
            let summary = module_fonts::validate_selection(&sel, &weights);
            let registry =
                module_fonts::default_registry_targets(Some(&weights), &wf.paths.fonts_dir);
            let substitutes =
                module_fonts::targets::font_substitutes_for_apply(&wf.paths.fonts_dir);
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "ok": summary.ok(),
                    "errors": summary.errors,
                    "warnings": summary.warnings,
                    "entries": summary.entries,
                    "registry_targets": registry,
                    "font_substitutes": substitutes,
                }))?
            );
            if !summary.ok() {
                std::process::exit(1);
            }
        }
        FontAction::Apply {
            regular,
            mono,
            variable,
            include_regional,
            no_normalize_metrics,
            no_substitutes,
            dry_run,
            fonts_dir,
            state_dir,
        } => {
            let wf = make_font_workflow(fonts_dir, state_dir);
            let weights = wf.system_weights();
            let mut sel = module_fonts::FontSelection::default();
            sel.set_primary_font(&regular, &weights)?;
            if let Some(m) = mono {
                sel.set_slot_override("consolas_regular", &m)?;
            }
            if let Some(v) = variable {
                sel.set_slot_override("variable", &v)?;
            }
            let res = wf.apply(
                &sel,
                !no_normalize_metrics,
                !no_substitutes,
                include_regional,
                dry_run,
            );
            println!("{}", serde_json::to_string_pretty(&res)?);
            if !res.ok {
                std::process::exit(1);
            }
        }
        FontAction::Restore {
            dry_run,
            fonts_dir,
            state_dir,
        } => {
            let wf = make_font_workflow(fonts_dir, state_dir);
            let res = wf.restore(dry_run);
            println!("{}", serde_json::to_string_pretty(&res)?);
            if !res.ok {
                std::process::exit(1);
            }
        }
        FontAction::Substitutes { restore, fonts_dir } => {
            if restore {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "set": module_fonts::FONT_SUBSTITUTES_RESTORE,
                        "delete": module_fonts::FONT_SUBSTITUTES_DELETE_ON_RESTORE,
                    }))?
                );
            } else {
                let default = module_fonts::FontRuntimePaths::discover();
                let dir = fonts_dir.unwrap_or(default.fonts_dir);
                let subs = module_fonts::targets::font_substitutes_for_apply(&dir);
                println!("{}", serde_json::to_string_pretty(&subs)?);
            }
        }
        FontAction::Catalog => {
            let families = module_fonts::builtin_curated_families();
            println!("{}", serde_json::to_string_pretty(&families)?);
        }
    }
    Ok(())
}
