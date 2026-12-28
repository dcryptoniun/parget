//! Native `eframe`/`egui` Control Hub application state, live loop, and navigation shell.

use crate::components::{badge_pill, register_builtin_demo_plugins, run_all_plugins};
use crate::theme::{apply_theme, hex_color};
use anim_engine::FramePacer;
use data_engine::{AudioSpectrumAnalyzer, MeasureRegistry, SensorCollector, generate_demo_samples};
use egui::{Align, Color32, Layout, RichText, ScrollArea};
use module_dock::{DockController, TopBarLayout};
use module_flyouts::{IndicatorFlyoutController, PowerFlyoutController};
use module_island::{IslandController, IslandNotification};
use module_startmenu::{StartMenuController, resolve_quick_folder};
use module_widgets::{SkinLayout, WidgetStudio};
use parget_core::{
    APP_NAME, DEFAULT_IPC_PORT, IpcCommand, IpcResponse, IpcServer, Localizer, MSIX_IDENTITY,
    PACKAGE_ID, PALETTE_HOTKEY, PaletteEngine, PargetConfig, QuickFolderKind, RegistryIndex,
    RegistryQuery, UiMode, ValidationReport, default_ipc_state_path, validate_package,
};
use plugin_host::{PluginHost, PluginOutput};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use worker_wallpaper::{
    PerMonitorWallpaperManager, PlaylistPlayer, RendererBackend, ScannedWallpaperEntry,
    TryOnDesktopSession,
};

/// Sidebar navigation tabs in Parget Control Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Overview,
    Island,
    Dock,
    StartMenu,
    Flyouts,
    Widgets,
    Wallpapers,
    Scenes,
    Activity,
    Lockscreen,
    Plugins,
    Themes,
    Fonts,
    Profiles,
    Store,
    Diagnostics,
    Settings,
}

impl NavTab {
    const ALL: [Self; 17] = [
        Self::Overview,
        Self::Island,
        Self::Dock,
        Self::StartMenu,
        Self::Flyouts,
        Self::Widgets,
        Self::Wallpapers,
        Self::Scenes,
        Self::Activity,
        Self::Lockscreen,
        Self::Plugins,
        Self::Themes,
        Self::Fonts,
        Self::Profiles,
        Self::Store,
        Self::Diagnostics,
        Self::Settings,
    ];

    fn locale_key(self) -> &'static str {
        match self {
            Self::Overview => "nav-overview",
            Self::Island => "nav-island",
            Self::Dock => "nav-dock",
            Self::StartMenu => "nav-start-menu",
            Self::Flyouts => "nav-flyouts",
            Self::Widgets => "nav-widgets",
            Self::Wallpapers => "nav-wallpapers",
            Self::Scenes => "nav-scenes",
            Self::Activity => "nav-activity",
            Self::Lockscreen => "nav-lockscreen",
            Self::Plugins => "nav-plugins",
            Self::Themes => "nav-themes",
            Self::Fonts => "nav-fonts",
            Self::Profiles => "nav-profiles",
            Self::Store => "nav-store",
            Self::Diagnostics => "nav-diagnostics",
            Self::Settings => "nav-settings",
        }
    }
}

/// Complete state of the Parget native Control Hub.
pub struct PargetHubApp {
    pub(crate) config: PargetConfig,
    pub(crate) config_path: PathBuf,
    pub(crate) localizer: Localizer,
    pub(crate) tab: NavTab,
    pub(crate) safe_mode: bool,
    pub(crate) status_toast: Option<String>,
    pub(crate) palette_open: bool,
    pub(crate) palette_query: String,
    pub(crate) installer_path: Option<PathBuf>,
    pub(crate) installer_report: Option<ValidationReport>,
    // Live subsystems
    pub(crate) pacer: FramePacer,
    pub(crate) sensors: SensorCollector,
    pub(crate) fft: AudioSpectrumAnalyzer,
    pub(crate) measures: MeasureRegistry,
    pub(crate) island: IslandController,
    pub(crate) dock: DockController,
    pub(crate) top_bar: TopBarLayout,
    pub(crate) studio: WidgetStudio,
    pub(crate) palette_engine: PaletteEngine,
    pub(crate) active_shader_preset: String,
    pub(crate) selected_widget_id: Option<String>,
    pub(crate) plugin_host: PluginHost,
    pub(crate) plugin_outputs: Vec<PluginOutput>,
    pub(crate) registry: RegistryIndex,
    pub(crate) registry_query: RegistryQuery,
    pub(crate) backend: RendererBackend,
    pub(crate) raw_toml_buffer: String,
    pub(crate) start_time: Instant,
    pub(crate) last_frame: Instant,
    pub(crate) last_sensor_poll: Instant,
    pub(crate) sim_mouse_x: f32,
    pub(crate) sim_mouse_y: f32,
    pub(crate) sim_cursor_dock_idx: Option<f32>,
    pub(crate) lockscreen_note: String,
    // Live IPC, multi-monitor manager, shader texture & interactive inputs
    _ipc_server: Option<IpcServer>,
    ipc_rx: Receiver<IpcCommand>,
    pub(crate) monitor_wallpapers: PerMonitorWallpaperManager,
    pub(crate) shader_preview_tex: Option<egui::TextureHandle>,
    pub(crate) last_shader_preview: Instant,
    pub(crate) rainmeter_import_path: String,
    pub(crate) island_note_draft: String,
    pub(crate) island_clip_search: String,
    pub(crate) new_dock_label: String,
    pub(crate) new_dock_cmd: String,
    pub(crate) try_on: Option<TryOnDesktopSession>,
    pub(crate) playlist_player: PlaylistPlayer,
    // Shell Suite: Power Flyout, System Indicator Flyouts, Start Menu & Quick File Browser
    pub(crate) power_flyout: PowerFlyoutController,
    pub(crate) indicators: IndicatorFlyoutController,
    pub(crate) start_menu: StartMenuController,
    pub(crate) new_pin_label: String,
    pub(crate) new_pin_cmd: String,
    pub(crate) new_pin_group: String,
    pub(crate) new_filter_app: String,
    pub(crate) wallpaper_scan_dir: String,
    pub(crate) scanned_wallpapers: Vec<ScannedWallpaperEntry>,
    pub(crate) playlist_add_draft: String,
    // Ambient Scenes, Depth Clock, Activity Monitor & Open Windows
    pub(crate) scene_preview_tex: Option<egui::TextureHandle>,
    pub(crate) scene_preview_dirty: bool,
    pub(crate) last_scene_palette: Option<worker_wallpaper::ExtractedPalette>,
    pub(crate) open_windows: Vec<win_bridge::WindowSummary>,
    pub(crate) top_processes: Vec<data_engine::ProcessSnapshot>,
    // System Fonts Manager
    pub(crate) fonts: crate::views::fonts::FontManagerState,
}

impl PargetHubApp {
    /// Creates a new Control Hub instance, optionally opening a `.pg*` file in the Installer modal.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>, install_file: Option<PathBuf>) -> Self {
        let config_path = PargetConfig::default_config_path();
        let config = PargetConfig::load_from_path(&config_path).unwrap_or_default();
        let localizer = Localizer::new(&config.locale);
        let safe_mode = win_bridge::is_safe_mode_requested();
        let backend = worker_wallpaper::probe_backend_with_preference(
            config.wallpaper.gpu_preference,
            false,
            config.wallpaper.auto_software_fallback,
        );
        let raw_toml_buffer = toml::to_string_pretty(&config).unwrap_or_default();

        apply_theme(
            &cc.egui_ctx,
            &config.theme,
            config.accessibility.high_contrast,
        );

        let mut sensors = SensorCollector::new(60);
        let snap = sensors.refresh().clone();
        let mut fft = AudioSpectrumAnalyzer::new(512, 24, 48_000.0);
        let spectrum = fft.analyze(&generate_demo_samples(512, 0.0, 48_000.0));

        let mut plugin_host = PluginHost::new();
        register_builtin_demo_plugins(&mut plugin_host);
        let plugin_outputs = run_all_plugins(&plugin_host, &snap, spectrum.peak);

        let mut island = IslandController::default();
        island.record_clipboard("com.mayank.parget");
        island.record_clipboard("https://github.com/mayank/parget-registry");
        island.add_to_shelf("system-pulse.pgskin");
        island.push_notification(IslandNotification {
            app: "Parget".to_string(),
            title: "Welcome to Parget".to_string(),
            body: "100% Native Rust · Alt+Space Palette · Alt+Q Power · Ctrl+Shift+Space Start"
                .to_string(),
            time_label: "now".to_string(),
        });

        let installer_report = install_file.as_deref().map(validate_package);
        let now = Instant::now();

        let (ipc_tx, ipc_rx) = mpsc::channel::<IpcCommand>();
        let state_path = default_ipc_state_path();
        let make_handler = {
            let tx = ipc_tx.clone();
            move |cmd: IpcCommand| match cmd {
                IpcCommand::Ping => IpcResponse::Ok {
                    message: "pong".to_string(),
                    data: Some(serde_json::json!({
                        "host": "parget-hub",
                        "package_id": PACKAGE_ID,
                    })),
                },
                IpcCommand::Diagnostics => IpcResponse::Ok {
                    message: "ok".to_string(),
                    data: Some(serde_json::json!({
                        "host": "parget-hub",
                        "package_id": PACKAGE_ID,
                    })),
                },
                other => {
                    let msg = format!("queued {other:?}");
                    let _ = tx.send(other);
                    IpcResponse::Ok {
                        message: msg,
                        data: None,
                    }
                }
            }
        };
        let ipc_server = IpcServer::start(DEFAULT_IPC_PORT, state_path.clone(), make_handler)
            .or_else(|_| {
                let tx = ipc_tx;
                IpcServer::start(0, state_path, move |cmd| match cmd {
                    IpcCommand::Ping => IpcResponse::Ok {
                        message: "pong".to_string(),
                        data: Some(serde_json::json!({
                            "host": "parget-hub",
                            "package_id": PACKAGE_ID,
                        })),
                    },
                    other => {
                        let msg = format!("queued {other:?}");
                        let _ = tx.send(other);
                        IpcResponse::Ok {
                            message: msg,
                            data: None,
                        }
                    }
                })
            })
            .ok();

        let detected_monitors = win_bridge::enumerate_monitors().unwrap_or_default();
        let monitor_wallpapers = PerMonitorWallpaperManager::from_monitors(
            &detected_monitors,
            "aurora-mesh",
            config.wallpaper.monitor_mode,
        );
        let initial_dir = resolve_quick_folder(QuickFolderKind::Home);
        let fonts = crate::views::fonts::FontManagerState::new(
            config.system_fonts.include_regional,
            config.system_fonts.catalog_repo.as_deref(),
        );

        Self {
            config,
            config_path,
            localizer,
            tab: NavTab::Overview,
            safe_mode,
            status_toast: None,
            palette_open: false,
            palette_query: String::new(),
            installer_path: install_file,
            installer_report,
            pacer: FramePacer::new(120),
            sensors,
            fft,
            measures: MeasureRegistry {
                sensors: snap,
                spectrum: Some(spectrum),
                media: data_engine::NowPlayingSnapshot {
                    title: "Midnight Shader".to_string(),
                    artist: "GerStudio".to_string(),
                    album: "Obsidian Sky".to_string(),
                    source_app: "GSMTC".to_string(),
                    duration_secs: 214.0,
                    position_secs: 84.0,
                    is_playing: true,
                    dominant_color_hex: "#38BDF8".to_string(),
                },
                recycle_bin: win_bridge::query_recycle_bin().unwrap_or_default(),
                weather: None,
            },
            island,
            dock: DockController::default(),
            top_bar: TopBarLayout::default(),
            studio: WidgetStudio::new(SkinLayout::core_system_pulse()),
            palette_engine: PaletteEngine::with_defaults(),
            active_shader_preset: "aurora-mesh".to_string(),
            selected_widget_id: Some("vitals-card".to_string()),
            plugin_host,
            plugin_outputs,
            registry: RegistryIndex::starter_index(),
            registry_query: RegistryQuery::default(),
            backend,
            raw_toml_buffer,
            start_time: now,
            last_frame: now,
            last_sensor_poll: now,
            sim_mouse_x: 0.5,
            sim_mouse_y: 0.4,
            sim_cursor_dock_idx: None,
            lockscreen_note: String::new(),
            _ipc_server: ipc_server,
            ipc_rx,
            monitor_wallpapers,
            shader_preview_tex: None,
            last_shader_preview: now - Duration::from_secs(1),
            rainmeter_import_path: String::new(),
            island_note_draft: String::new(),
            island_clip_search: String::new(),
            new_dock_label: String::new(),
            new_dock_cmd: String::new(),
            try_on: None,
            playlist_player: PlaylistPlayer::new(0x5041_5247),
            power_flyout: PowerFlyoutController::default(),
            indicators: IndicatorFlyoutController::default(),
            start_menu: StartMenuController::default(),
            new_pin_label: String::new(),
            new_pin_cmd: String::new(),
            new_pin_group: "Pinned".to_string(),
            new_filter_app: String::new(),
            wallpaper_scan_dir: initial_dir.display().to_string(),
            scanned_wallpapers: Vec::new(),
            playlist_add_draft: String::new(),
            scene_preview_tex: None,
            scene_preview_dirty: true,
            last_scene_palette: None,
            open_windows: Vec::new(),
            top_processes: Vec::new(),
            fonts,
        }
    }

    pub(crate) fn save_config(&mut self) {
        match self.config.save_to_path(&self.config_path) {
            Ok(()) => {
                self.raw_toml_buffer = toml::to_string_pretty(&self.config).unwrap_or_default();
                self.status_toast = Some(format!("Saved config to {}", self.config_path.display()));
            }
            Err(err) => {
                self.status_toast = Some(format!("Save error: {err}"));
            }
        }
    }

    fn tick_live(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.001, 0.1);
        self.last_frame = now;

        if now.duration_since(self.last_sensor_poll) >= Duration::from_millis(1000) {
            self.last_sensor_poll = now;
            let snap = self.sensors.refresh().clone();
            let t = self.start_time.elapsed().as_secs_f32();
            let spec = self.fft.analyze(&generate_demo_samples(512, t, 48_000.0));
            self.plugin_outputs = run_all_plugins(&self.plugin_host, &snap, spec.peak);
            self.measures.sensors = snap;
            self.measures.spectrum = Some(spec);
            if self.measures.media.is_playing && self.measures.media.duration_secs > 0.0 {
                self.measures.media.position_secs =
                    (self.measures.media.position_secs + 1.0) % self.measures.media.duration_secs;
            }
            if let Ok(locks) = win_bridge::query_lock_keys() {
                let _ =
                    self.indicators
                        .poll_lock_keys(&self.config.indicator_flyouts, locks, false);
            }
        }

        let island_active = self.island.tick(
            dt,
            &self.config.island,
            false,
            self.config.accessibility.reduce_motion,
        );
        let dock_active = self.dock.tick(dt, self.config.accessibility.reduce_motion);
        self.indicators.tick(dt);
        let animating = island_active || dock_active || self.indicators.active.is_some();
        let state = self
            .pacer
            .record_frame(Duration::from_secs_f32(dt), animating);

        // Global shortcuts.
        if self.config.command_palette_enabled
            && ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::Space))
        {
            self.palette_open = !self.palette_open;
        }
        if self.config.power_flyout.enabled
            && ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::Q))
        {
            self.power_flyout.toggle(&self.config.power_flyout);
        }
        if self.config.start_menu.enabled
            && ctx
                .input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::Space))
        {
            self.start_menu.open = !self.start_menu.open;
        }
        if ctx.input(|i| {
            i.modifiers.ctrl && i.modifiers.alt && i.modifiers.shift && i.key_pressed(egui::Key::R)
        }) {
            let _ = self.dock.panic_restore();
            self.status_toast =
                Some("Stock Windows taskbar restored via panic hotkey.".to_string());
        }

        // Global wallpaper hotkeys: Ctrl+Alt+P pause, M mute, N next.
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::P)) {
            self.config.wallpaper.enabled = !self.config.wallpaper.enabled;
            self.monitor_wallpapers
                .set_manual_pause(None, !self.config.wallpaper.enabled);
            self.status_toast = Some(if self.config.wallpaper.enabled {
                "Wallpaper resumed (Ctrl+Alt+P).".to_string()
            } else {
                "Wallpaper paused (Ctrl+Alt+P).".to_string()
            });
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::M)) {
            self.config.wallpaper.mute_audio = !self.config.wallpaper.mute_audio;
            self.status_toast = Some(if self.config.wallpaper.mute_audio {
                "Wallpaper audio muted (Ctrl+Alt+M).".to_string()
            } else {
                "Wallpaper audio unmuted (Ctrl+Alt+M).".to_string()
            });
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.alt && i.key_pressed(egui::Key::N))
            && let Some(next_id) = self.playlist_player.next(&self.config.wallpaper.playlist)
        {
            self.active_shader_preset = next_id.clone();
            self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
            self.monitor_wallpapers.set_shader(None, &next_id);
            self.status_toast = Some(format!("Next wallpaper: {next_id} (Ctrl+Alt+N)"));
        }

        // Global window snapping hotkeys: Ctrl+Alt+Arrows, Ctrl+Alt+Enter, Ctrl+Alt+C.
        if self.config.window_tiling.enabled {
            let snap_target = ctx.input(|i| {
                if !i.modifiers.ctrl || !i.modifiers.alt {
                    return None;
                }
                if i.key_pressed(egui::Key::ArrowLeft) {
                    Some(win_bridge::WindowSnapPosition::LeftHalf)
                } else if i.key_pressed(egui::Key::ArrowRight) {
                    Some(win_bridge::WindowSnapPosition::RightHalf)
                } else if i.key_pressed(egui::Key::ArrowUp) {
                    Some(win_bridge::WindowSnapPosition::TopHalf)
                } else if i.key_pressed(egui::Key::ArrowDown) {
                    Some(win_bridge::WindowSnapPosition::BottomHalf)
                } else if i.key_pressed(egui::Key::Enter) {
                    Some(win_bridge::WindowSnapPosition::Maximize)
                } else if i.key_pressed(egui::Key::C) {
                    Some(win_bridge::WindowSnapPosition::Center)
                } else {
                    None
                }
            });
            if let Some(pos) = snap_target {
                let _ = win_bridge::snap_foreground_window(
                    pos,
                    self.config.window_tiling.gap_px,
                    self.config.window_tiling.outer_margin_px,
                );
                self.status_toast = Some(format!("Snapped foreground window: {pos:?}"));
            }
        }

        // Tick Try-on-Desktop auto-revert countdown.
        if let Some(ref mut session) = self.try_on
            && let Some(prev) = session.tick(dt)
        {
            self.active_shader_preset = prev.clone();
            self.config.wallpaper.active_wallpaper = Some(format!("core.{prev}"));
            self.monitor_wallpapers.set_shader(None, &prev);
            self.try_on = None;
            self.status_toast = Some(format!("Try-on-Desktop expired; reverted to '{prev}'."));
        }

        // Tick timed wallpaper playlist rotation.
        if self.try_on.is_none()
            && self.config.wallpaper.enabled
            && let Some(next_id) = self
                .playlist_player
                .tick(dt, &self.config.wallpaper.playlist)
        {
            self.active_shader_preset = next_id.clone();
            self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
            self.monitor_wallpapers.set_shader(None, &next_id);
            self.status_toast = Some(format!("Playlist switched to '{next_id}'."));
        }

        // Dynamically tint Control Hub accent color from active Now Playing track.
        if self.config.wallpaper.match_media_accent
            && self.config.theme.accent_hex != self.measures.media.dominant_color_hex
        {
            self.config.theme.accent_hex = self.measures.media.dominant_color_hex.clone();
            apply_theme(
                ctx,
                &self.config.theme,
                self.config.accessibility.high_contrast,
            );
        }

        // Drain live IPC commands from `parget` CLI.
        while let Ok(cmd) = self.ipc_rx.try_recv() {
            match cmd {
                IpcCommand::WallpaperSet { path, monitor } => {
                    let target = monitor.map(|m| format!("DISPLAY{m}"));
                    self.monitor_wallpapers.set_shader(target.as_deref(), &path);
                    self.active_shader_preset = path.clone();
                    self.config.wallpaper.active_wallpaper = Some(path.clone());
                    self.config.wallpaper.enabled = true;
                    self.status_toast = Some(format!("IPC: wallpaper set to {path}"));
                }
                IpcCommand::WallpaperPause => {
                    self.config.wallpaper.enabled = false;
                    self.monitor_wallpapers.set_manual_pause(None, true);
                    self.status_toast = Some("IPC: wallpaper paused.".to_string());
                }
                IpcCommand::WallpaperResume => {
                    self.config.wallpaper.enabled = true;
                    self.monitor_wallpapers.set_manual_pause(None, false);
                    self.status_toast = Some("IPC: wallpaper resumed.".to_string());
                }
                IpcCommand::WallpaperNext => {
                    if let Some(next_id) =
                        self.playlist_player.next(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = next_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                        self.monitor_wallpapers.set_shader(None, &next_id);
                        self.status_toast = Some(format!("IPC: next wallpaper '{next_id}'"));
                    }
                }
                IpcCommand::WallpaperMuteToggle => {
                    self.config.wallpaper.mute_audio = !self.config.wallpaper.mute_audio;
                    self.status_toast = Some(format!(
                        "IPC: wallpaper audio muted = {}",
                        self.config.wallpaper.mute_audio
                    ));
                }
                IpcCommand::PowerFlyoutToggle => {
                    self.power_flyout.toggle(&self.config.power_flyout);
                }
                IpcCommand::StartMenuToggle => {
                    self.start_menu.open = !self.start_menu.open;
                }
                IpcCommand::ToggleDesktopIcons => {
                    let cur = win_bridge::are_desktop_icons_visible();
                    let next = !cur;
                    let _ = win_bridge::set_desktop_icons_visible(next);
                    self.config.dock.hide_desktop_icons = !next;
                    self.status_toast = Some(format!("IPC: desktop icons visible = {next}"));
                }
                IpcCommand::WindowSnap { position } => {
                    let pos = match position.as_str() {
                        "left" => win_bridge::WindowSnapPosition::LeftHalf,
                        "right" => win_bridge::WindowSnapPosition::RightHalf,
                        "top" => win_bridge::WindowSnapPosition::TopHalf,
                        "bottom" => win_bridge::WindowSnapPosition::BottomHalf,
                        "tl" => win_bridge::WindowSnapPosition::TopLeftQuarter,
                        "tr" => win_bridge::WindowSnapPosition::TopRightQuarter,
                        "bl" => win_bridge::WindowSnapPosition::BottomLeftQuarter,
                        "br" => win_bridge::WindowSnapPosition::BottomRightQuarter,
                        "max" => win_bridge::WindowSnapPosition::Maximize,
                        _ => win_bridge::WindowSnapPosition::Center,
                    };
                    let _ = win_bridge::snap_foreground_window(
                        pos,
                        self.config.window_tiling.gap_px,
                        self.config.window_tiling.outer_margin_px,
                    );
                    self.status_toast = Some(format!("IPC: snapped window ({position})"));
                }
                IpcCommand::SceneApply { id, hour } => {
                    self.config.ambient_scenes.active_scene = id.clone();
                    if let Some(h) = hour {
                        self.config.ambient_scenes.preview_hour = h.rem_euclid(24.0);
                    }
                    self.scene_preview_dirty = true;
                    self.tab = NavTab::Scenes;
                    self.status_toast = Some(format!("IPC: selected scene '{id}'"));
                }
                IpcCommand::WallpaperRestoreOriginal => {
                    if let Some(orig) = self.config.ambient_scenes.original_wallpaper_backup.clone()
                    {
                        let _ = win_bridge::set_desktop_wallpaper_path(&orig);
                        self.status_toast = Some(format!("IPC: restored wallpaper {orig}"));
                    }
                }
                IpcCommand::ProfileLoad { id } => {
                    if self.config.apply_profile(&id).is_ok() {
                        apply_theme(
                            ctx,
                            &self.config.theme,
                            self.config.accessibility.high_contrast,
                        );
                        self.status_toast = Some(format!("IPC: activated profile '{id}'"));
                    }
                }
                IpcCommand::PaletteToggle => {
                    self.palette_open = !self.palette_open;
                }
                IpcCommand::FontStatus => {
                    self.fonts
                        .refresh_preflight(self.config.system_fonts.include_regional);
                    self.tab = NavTab::Fonts;
                    self.status_toast = Some(format!(
                        "IPC: fonts state = {}",
                        self.fonts.preflight.install_state.label()
                    ));
                }
                IpcCommand::FontRestore => {
                    let res = self.fonts.workflow.restore(false);
                    self.status_toast = Some(format!("IPC: {}", res.message));
                    self.fonts.last_result = Some(res);
                    self.fonts
                        .refresh_preflight(self.config.system_fonts.include_regional);
                }
                IpcCommand::PanicRestoreTaskbar => {
                    let _ = self.dock.panic_restore();
                    self.status_toast = Some("IPC: stock Windows taskbar restored.".to_string());
                }
                _ => {}
            }
        }

        if state == anim_engine::RenderState::Active {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    pub(crate) fn accent(&self) -> Color32 {
        hex_color(
            &self.config.theme.accent_hex,
            Color32::from_rgb(56, 189, 248),
        )
    }

    pub(crate) fn accent2(&self) -> Color32 {
        hex_color(
            &self.config.theme.accent_secondary_hex,
            Color32::from_rgb(129, 140, 248),
        )
    }

    fn render_sidebar(&mut self, ui: &mut egui::Ui) {
        let panel = if self.config.accessibility.rtl {
            egui::Panel::right("parget_nav")
        } else {
            egui::Panel::left("parget_nav")
        };
        let accent = self.accent();
        panel.resizable(false).default_size(214.0).show(ui, |ui| {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("◈").size(22.0).color(accent));
                ui.vertical(|ui| {
                    ui.label(RichText::new(APP_NAME).size(19.0).strong());
                    ui.label(
                        RichText::new(MSIX_IDENTITY)
                            .size(10.5)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );
                });
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);

            ScrollArea::vertical().show(ui, |ui| {
                for tab in NavTab::ALL {
                    let selected = self.tab == tab;
                    let label = self.localizer.t(tab.locale_key());
                    let text = if selected {
                        RichText::new(label).color(Color32::WHITE).strong()
                    } else {
                        RichText::new(label).color(Color32::from_rgb(186, 198, 214))
                    };
                    if ui.selectable_label(selected, text).clicked() {
                        self.tab = tab;
                    }
                }
            });

            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                ui.add_space(6.0);
                if ui
                    .button(self.localizer.t("action-restore-taskbar"))
                    .clicked()
                {
                    let _ = self.dock.panic_restore();
                    self.status_toast = Some("Stock taskbar restored.".to_string());
                }
                ui.label(
                    RichText::new(self.localizer.t("status-panic-hint"))
                        .size(10.5)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.separator();
            });
        });
    }

    fn render_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("parget_topbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.localizer.t(self.tab.locale_key()))
                        .size(16.0)
                        .strong(),
                );
                ui.add_space(12.0);
                let idle_text = if self.pacer.state() == anim_engine::RenderState::IdleSleep {
                    self.localizer.t("status-idle-sleep")
                } else {
                    self.localizer.t("status-active-frames")
                };
                badge_pill(ui, &idle_text, Color32::from_rgb(52, 211, 153));
                badge_pill(
                    ui,
                    &format!("Profile: {}", self.config.active_profile),
                    self.accent2(),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(self.localizer.t("action-save")).clicked() {
                        self.save_config();
                    }
                    if ui.button(format!("⌘ {PALETTE_HOTKEY}")).clicked() {
                        self.palette_open = !self.palette_open;
                    }
                    if ui.button("⏻ Alt+Q").clicked() {
                        self.power_flyout.toggle(&self.config.power_flyout);
                    }
                    let power = self.config.ui_mode == UiMode::Power;
                    let mode_label = if power {
                        self.localizer.t("mode-power")
                    } else {
                        self.localizer.t("mode-simple")
                    };
                    if ui.selectable_label(power, mode_label).clicked() {
                        self.config.ui_mode = if power { UiMode::Simple } else { UiMode::Power };
                    }
                });
            });

            if self.safe_mode {
                ui.colored_label(
                    Color32::from_rgb(251, 191, 36),
                    self.localizer.t("safe-mode-banner"),
                );
            }
            if let Some(ref toast) = self.status_toast {
                ui.colored_label(self.accent(), toast);
            }
        });
    }
}

impl eframe::App for PargetHubApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick_live(&ctx);
        self.render_sidebar(ui);
        self.render_top_bar(ui);

        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| match self.tab {
                NavTab::Overview => self.view_overview(ui),
                NavTab::Island => self.view_island(ui),
                NavTab::Dock => self.view_dock(ui),
                NavTab::StartMenu => self.view_start_menu(ui),
                NavTab::Flyouts => self.view_flyouts(ui),
                NavTab::Widgets => self.view_widgets(ui),
                NavTab::Wallpapers => self.view_wallpapers(ui),
                NavTab::Scenes => self.view_scenes(ui, &ctx),
                NavTab::Activity => self.view_activity(ui),
                NavTab::Lockscreen => self.view_lockscreen(ui),
                NavTab::Plugins => self.view_plugins(ui),
                NavTab::Themes => self.view_themes(ui, &ctx),
                NavTab::Fonts => self.view_fonts(ui),
                NavTab::Profiles => self.view_profiles(ui, &ctx),
                NavTab::Store => self.view_store(ui),
                NavTab::Diagnostics => self.view_diagnostics(ui),
                NavTab::Settings => self.view_settings(ui, &ctx),
            });
        });

        self.render_palette_modal(&ctx);
        self.render_power_flyout_overlay(&ctx);
        self.render_start_menu_overlay(&ctx);
        self.render_indicator_overlay(&ctx);
        self.render_installer_modal(&ctx);
    }
}
