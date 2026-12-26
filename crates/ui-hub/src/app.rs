//! Native `eframe`/`egui` Control Hub application state and views.

use crate::theme::{apply_theme, hex_color};
use anim_engine::FramePacer;
use data_engine::{
    AudioSpectrumAnalyzer, MeasureRegistry, SensorCollector, eval_expression, generate_demo_samples,
};
use egui::{Align, Color32, CornerRadius, Frame, Layout, Pos2, RichText, ScrollArea, Stroke, Vec2};
use module_dock::{DockController, TaskbarContext, TopBarLayout};
use module_island::{IslandController, IslandModule, IslandNotification, IslandState};
use module_lockscreen::{LockscreenOverlayContent, render_lockscreen_wallpaper};
use module_widgets::{
    MeterKind, SkinLayout, WidgetInstance, WidgetPreset, WidgetStudio, detect_alignment_guides,
    import_rainmeter_ini, import_rainmeter_rmskin, snap_to_grid,
};
use parget_core::{
    APP_NAME, Capability, DEFAULT_IPC_PORT, DockMode, GpuPreference, IpcCommand, IpcResponse,
    IpcServer, IslandMode, LEAD_DEVELOPER, Localizer, MSIX_IDENTITY, MultiMonitorMode, PACKAGE_ID,
    PALETTE_HOTKEY, PackageKind, PackageManifest, PaletteAction, PaletteEngine, PargetConfig,
    RegistryIndex, RegistryQuery, STUDIO_NAME, SuiteBundle, SurfaceMaterial, ThemeConfig, UiMode,
    UpdateChannel, ValidationReport, WallpaperAdjustments, WallpaperFit, default_ipc_state_path,
    export_suite_pack, extract_package, validate_package,
};
use plugin_host::{
    CapabilityGrantSet, LoadedPlugin, PluginHost, PluginOutput, PluginRuntime, UiNode,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use worker_wallpaper::{
    BUILTIN_SHADERS, DEFAULT_AURORA_WGSL, PerMonitorWallpaperManager, PlaylistPlayer,
    RendererBackend, ShaderUniforms, TryOnDesktopSession, apply_adjustments,
    render_shader_cpu_image,
};

/// Sidebar navigation tabs in Parget Control Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Overview,
    Island,
    Dock,
    Widgets,
    Wallpapers,
    Lockscreen,
    Plugins,
    Themes,
    Profiles,
    Store,
    Diagnostics,
    Settings,
}

impl NavTab {
    const ALL: [Self; 12] = [
        Self::Overview,
        Self::Island,
        Self::Dock,
        Self::Widgets,
        Self::Wallpapers,
        Self::Lockscreen,
        Self::Plugins,
        Self::Themes,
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
            Self::Widgets => "nav-widgets",
            Self::Wallpapers => "nav-wallpapers",
            Self::Lockscreen => "nav-lockscreen",
            Self::Plugins => "nav-plugins",
            Self::Themes => "nav-themes",
            Self::Profiles => "nav-profiles",
            Self::Store => "nav-store",
            Self::Diagnostics => "nav-diagnostics",
            Self::Settings => "nav-settings",
        }
    }
}

/// Complete state of the Parget native Control Hub.
pub struct PargetHubApp {
    config: PargetConfig,
    config_path: PathBuf,
    localizer: Localizer,
    tab: NavTab,
    safe_mode: bool,
    status_toast: Option<String>,
    palette_open: bool,
    palette_query: String,
    installer_path: Option<PathBuf>,
    installer_report: Option<ValidationReport>,
    // Live subsystems
    pacer: FramePacer,
    sensors: SensorCollector,
    fft: AudioSpectrumAnalyzer,
    measures: MeasureRegistry,
    island: IslandController,
    dock: DockController,
    top_bar: TopBarLayout,
    studio: WidgetStudio,
    palette_engine: PaletteEngine,
    active_shader_preset: String,
    selected_widget_id: Option<String>,
    plugin_host: PluginHost,
    plugin_outputs: Vec<PluginOutput>,
    registry: RegistryIndex,
    registry_query: RegistryQuery,
    backend: RendererBackend,
    raw_toml_buffer: String,
    start_time: Instant,
    last_frame: Instant,
    last_sensor_poll: Instant,
    sim_mouse_x: f32,
    sim_mouse_y: f32,
    sim_cursor_dock_idx: Option<f32>,
    lockscreen_note: String,
    // Batch 10: live IPC, multi-monitor manager, shader texture & interactive inputs
    _ipc_server: Option<IpcServer>,
    ipc_rx: Receiver<IpcCommand>,
    monitor_wallpapers: PerMonitorWallpaperManager,
    shader_preview_tex: Option<egui::TextureHandle>,
    last_shader_preview: Instant,
    rainmeter_import_path: String,
    island_note_draft: String,
    island_clip_search: String,
    new_dock_label: String,
    new_dock_cmd: String,
    try_on: Option<TryOnDesktopSession>,
    playlist_player: PlaylistPlayer,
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
            body: "100% Native Rust · Zero WebView · Press Alt+Space for Command Palette"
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
        }
    }

    fn save_config(&mut self) {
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
        }

        let island_active = self.island.tick(
            dt,
            &self.config.island,
            false,
            self.config.accessibility.reduce_motion,
        );
        let dock_active = self.dock.tick(dt, self.config.accessibility.reduce_motion);
        let animating = island_active || dock_active;
        let state = self
            .pacer
            .record_frame(Duration::from_secs_f32(dt), animating);

        // Global shortcut: Alt+Space toggles Command Palette.
        if self.config.command_palette_enabled
            && ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::Space))
        {
            self.palette_open = !self.palette_open;
        }
        // Global panic restore shortcut: Ctrl+Alt+Shift+R.
        if ctx.input(|i| {
            i.modifiers.ctrl && i.modifiers.alt && i.modifiers.shift && i.key_pressed(egui::Key::R)
        }) {
            let _ = self.dock.panic_restore();
            self.status_toast =
                Some("Stock Windows taskbar restored via panic hotkey.".to_string());
        }

        // Global wallpaper hotkeys (inspired by frame-rust): Ctrl+Alt+P pause, M mute, N next.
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

    fn accent(&self) -> Color32 {
        hex_color(
            &self.config.theme.accent_hex,
            Color32::from_rgb(56, 189, 248),
        )
    }

    fn accent2(&self) -> Color32 {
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
        panel.resizable(false).default_size(210.0).show(ui, |ui| {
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

    fn view_overview(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let accent2 = self.accent2();
        ui.label(
            RichText::new(self.localizer.t("app-tagline"))
                .size(14.0)
                .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(10.0);

        ui.horizontal_wrapped(|ui| {
            metric_card(
                ui,
                "CPU Load",
                &format!("{:.0}%", self.measures.sensors.cpu_total_percent),
                &format!("{} cores", self.measures.sensors.cpu_per_core.len()),
                accent,
            );
            metric_card(
                ui,
                "Memory",
                &format!("{:.0}%", self.measures.sensors.memory_percent),
                &data_engine::format_bytes(self.measures.sensors.memory_used_bytes),
                accent2,
            );
            metric_card(
                ui,
                "Uptime",
                &data_engine::format_uptime(self.measures.sensors.uptime_secs),
                &self.measures.sensors.hostname,
                Color32::from_rgb(52, 211, 153),
            );
            metric_card(
                ui,
                "Identity",
                MSIX_IDENTITY,
                PACKAGE_ID,
                Color32::from_rgb(244, 114, 182),
            );
        });

        ui.add_space(12.0);
        ui.heading("Quick Suite Toggles");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.config.island.enabled, "Live Island");
            ui.checkbox(&mut self.config.dock.enabled, "Glass Dock / Bar");
            ui.checkbox(&mut self.config.widgets.enabled, "Desktop Widgets");
            ui.checkbox(&mut self.config.wallpaper.enabled, "Live Wallpaper");
            ui.checkbox(
                &mut self.config.command_palette_enabled,
                "Command Palette (Alt+Space)",
            );
        });

        ui.add_space(12.0);
        card_frame(ui, |ui| {
            ui.heading("Active Backend & Guardrails");
            ui.label(format!("Renderer backend: {:?}", self.backend));
            ui.label(format!(
                "Stock taskbar hidden: {}",
                win_bridge::is_taskbar_hidden()
            ));
            ui.label("Unsafe isolation: strictly inside crates/win-bridge (all other crates #![forbid(unsafe_code)])");
            ui.label("Zero WebView · Zero Electron · Zero DLL injection");
        });
    }

    fn view_island(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        card_frame(ui, |ui| {
            ui.heading("Live Island Preview");
            ui.horizontal(|ui| {
                if ui.button("Hidden").clicked() {
                    self.island.set_state(IslandState::Hidden);
                }
                if ui.button("Compact Pill").clicked() {
                    self.island.set_state(IslandState::CompactPill);
                }
                if ui.button("Expanded Card").clicked() {
                    self.island.set_state(IslandState::ExpandedCard);
                }
                if ui.button("Thin Line").clicked() {
                    self.island.set_state(IslandState::ThinLine);
                }
                if ui.button("Volume HUD").clicked() {
                    self.island.show_hud("Volume", 0.72, false);
                }
                if ui.button("Brightness").clicked() {
                    self.island.show_hud("Brightness", 0.85, false);
                }
                if ui.button("Mic").clicked() {
                    self.island.show_hud("Microphone", 0.0, true);
                }
                if ui.button("Bluetooth").clicked() {
                    self.island.show_hud("Bluetooth", 0.90, false);
                }
            });
            ui.add_space(8.0);
            let w = self.island.size.x.value;
            let h = self.island.size.y.value;
            let r = self.island.radius.value.round() as u8;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(w.max(80.0), h.max(8.0)), egui::Sense::hover());
            self.island.hovered = resp.hovered();
            ui.painter()
                .rect_filled(rect, CornerRadius::same(r), Color32::from_rgb(10, 12, 20));
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(r),
                Stroke::new(1.5, accent),
                egui::StrokeKind::Inside,
            );
            let label = match self.island.state {
                IslandState::Hidden => "",
                IslandState::ThinLine => "────────",
                IslandState::CompactPill => "♫ Midnight Shader  ·  01:24",
                IslandState::ExpandedCard => {
                    if let Some(ref hud) = self.island.hud {
                        &format!(
                            "{}  {}{:.0}%",
                            hud.label,
                            if hud.muted { "MUTED · " } else { "" },
                            hud.value * 100.0
                        )
                    } else {
                        "♫ Midnight Shader — GerStudio  |  Pomodoro ready"
                    }
                }
            };
            if !label.is_empty() {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(13.0),
                    Color32::WHITE,
                );
            }
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            card_frame(ui, |ui| {
                ui.heading("Modules");
                ui.checkbox(&mut self.config.island.oled_auto_hide, "OLED auto-hide");
                ui.checkbox(
                    &mut self.config.island.thin_line_on_maximized,
                    "Thin line on maximized",
                );
                ui.checkbox(&mut self.config.island.module_media, "Media + Visualizer");
                ui.checkbox(
                    &mut self.config.island.module_notifications,
                    "WinRT Notifications (sparse MSIX)",
                );
                ui.checkbox(
                    &mut self.config.island.module_hud,
                    "Volume / Brightness / Mic HUD",
                );
                ui.checkbox(
                    &mut self.config.island.module_clipboard,
                    "Clipboard History",
                );
                ui.checkbox(&mut self.config.island.module_file_shelf, "File Shelf");
                ui.checkbox(&mut self.config.island.module_pomodoro, "Pomodoro Timer");
                ui.checkbox(&mut self.config.island.module_notes, "Quick Notes");
                egui::ComboBox::from_label("Resting mode")
                    .selected_text(format!("{:?}", self.config.island.mode))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.config.island.mode,
                            IslandMode::Hidden,
                            "Hidden",
                        );
                        ui.selectable_value(
                            &mut self.config.island.mode,
                            IslandMode::Compact,
                            "Compact",
                        );
                        ui.selectable_value(
                            &mut self.config.island.mode,
                            IslandMode::ThinLine,
                            "Thin Line",
                        );
                    });
            });

            card_frame(ui, |ui| {
                ui.heading("Pomodoro, Notes & Clipboard");
                ui.label(format!(
                    "{} ({})",
                    self.island.pomodoro.formatted_remaining(),
                    if self.island.pomodoro.is_focus_phase {
                        "Focus"
                    } else {
                        "Break"
                    }
                ));
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.island.pomodoro.running {
                            "Pause"
                        } else {
                            "Start"
                        })
                        .clicked()
                    {
                        self.island.pomodoro.running = !self.island.pomodoro.running;
                        self.island.active_module = IslandModule::Pomodoro;
                    }
                    if ui.button("Reset").clicked() {
                        self.island.pomodoro.reset();
                    }
                });
                ui.separator();
                ui.label("Multi-Notes:");
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.island_note_draft);
                    if ui.button("Add Note").clicked() {
                        let txt = self.island_note_draft.clone();
                        self.island.add_note(txt);
                        self.island_note_draft.clear();
                    }
                });
                let mut remove_note_idx = None;
                for (i, n) in self.island.notes.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("• {n}"));
                        if ui.small_button("×").clicked() {
                            remove_note_idx = Some(i);
                        }
                    });
                }
                if let Some(idx) = remove_note_idx {
                    self.island.remove_note(idx);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Clipboard:");
                    ui.text_edit_singleline(&mut self.island_clip_search);
                });
                let mut toggle_pin: Option<String> = None;
                let hits: Vec<String> = self
                    .island
                    .search_clipboard(&self.island_clip_search)
                    .into_iter()
                    .take(4)
                    .map(str::to_string)
                    .collect();
                for entry in hits {
                    let is_pinned = self.island.pinned_clipboard.contains(&entry);
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(if is_pinned { "Unpin" } else { "Pin" })
                            .clicked()
                        {
                            toggle_pin = Some(entry.clone());
                        }
                        ui.label(entry);
                    });
                }
                if let Some(e) = toggle_pin {
                    self.island.toggle_pin_clipboard(&e);
                }
                ui.label(format!(
                    "Notifications: {}  |  Clipboard: {} ({} pinned)  |  Shelf: {}",
                    self.island.notifications.len(),
                    self.island.clipboard_history.len(),
                    self.island.pinned_clipboard.len(),
                    self.island.file_shelf.len()
                ));
                ui.horizontal(|ui| {
                    if ui.button("Clear Notifs").clicked() {
                        self.island.clear_notifications();
                    }
                    if ui.button("Clear Unpinned").clicked() {
                        self.island.clear_clipboard();
                    }
                    if ui.button("Clear Shelf").clicked() {
                        self.island.clear_shelf();
                    }
                });
            });
        });
    }

    fn view_dock(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        card_frame(ui, |ui| {
            ui.heading("Glass Dock Magnification Preview");
            let hover_before = self.sim_cursor_dock_idx;
            let mut hovered_idx = None;
            ui.horizontal(|ui| {
                for (i, entry) in self.dock.items.iter().enumerate() {
                    let s = entry.scale.value;
                    let sz = 36.0 * s;
                    let color = hex_color(&entry.item.color_hex, accent);
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(sz), egui::Sense::hover());
                    if resp.hovered() {
                        hovered_idx = Some(i as f32);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(12),
                        color.gamma_multiply(0.28),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(12),
                        Stroke::new(1.5, color),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        entry.item.label.chars().next().unwrap_or('•').to_string(),
                        egui::FontId::proportional(14.0 * s.sqrt()),
                        Color32::WHITE,
                    );
                }
            });
            if hovered_idx != hover_before {
                self.sim_cursor_dock_idx = hovered_idx;
                self.dock
                    .update_hover(hovered_idx, self.config.dock.magnification);
            }
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Mode & Safety");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.config.dock.mode,
                    DockMode::GlassDock,
                    "Glass Dock",
                );
                ui.selectable_value(
                    &mut self.config.dock.mode,
                    DockMode::ModernTaskbar,
                    "Modern Taskbar",
                );
                ui.selectable_value(
                    &mut self.config.dock.mode,
                    DockMode::TopBar,
                    "Top Status Bar",
                );
            });
            ui.add(
                egui::Slider::new(&mut self.config.dock.icon_size, 28.0..=72.0).text("Icon size"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.dock.magnification, 1.0..=2.0)
                    .text("Magnification"),
            );
            ui.checkbox(
                &mut self.config.dock.reserve_appbar_space,
                "Reserve screen space (SHAppBarMessage)",
            );
            ui.checkbox(
                &mut self.config.dock.show_twm_workspaces,
                "Show GlazeWM / Komorebi workspaces",
            );
            ui.checkbox(&mut self.dock.auto_hide, "Auto-hide behind screen edge");
            let mut hide = self.config.dock.hide_stock_taskbar;
            if ui
                .checkbox(&mut hide, "Hide stock Windows taskbar (RAII TaskbarGuard)")
                .changed()
            {
                self.config.dock.hide_stock_taskbar = hide;
                if let Err(err) = self.dock.sync_stock_taskbar_guard(hide) {
                    self.status_toast = Some(format!("Taskbar guard error: {err}"));
                }
            }
            let mat = self
                .dock
                .resolve_material(&self.config.dock, &TaskbarContext::default());
            ui.label(format!(
                "Resolved desktop material (TranslucentTB parity): {mat:?}"
            ));
            if ui.button("Apply Taskbar Accent Now").clicked() {
                match self
                    .dock
                    .apply_translucent_taskbar(&self.config.dock, &TaskbarContext::default())
                {
                    Ok(a) => self.status_toast = Some(format!("Applied accent {:?}", a.state)),
                    Err(e) => self.status_toast = Some(format!("Accent error: {e}")),
                }
            }
            ui.separator();
            ui.label("Pinned Dock Items:");
            let mut move_left: Option<String> = None;
            let mut move_right: Option<String> = None;
            let mut unpin: Option<String> = None;
            for entry in &self.dock.items {
                ui.horizontal(|ui| {
                    ui.label(format!("{} ({})", entry.item.label, entry.item.command));
                    if ui.small_button("◀").clicked() {
                        move_left = Some(entry.item.id.clone());
                    }
                    if ui.small_button("▶").clicked() {
                        move_right = Some(entry.item.id.clone());
                    }
                    if ui.small_button("Unpin").clicked() {
                        unpin = Some(entry.item.id.clone());
                    }
                });
            }
            if let Some(id) = move_left {
                self.dock.reorder_item(&id, false);
            }
            if let Some(id) = move_right {
                self.dock.reorder_item(&id, true);
            }
            if let Some(id) = unpin {
                self.dock.unpin_item(&id);
            }
            ui.horizontal(|ui| {
                ui.label("Pin:");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_dock_label)
                        .hint_text("Label")
                        .desired_width(100.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_dock_cmd)
                        .hint_text("app.exe / https://")
                        .desired_width(140.0),
                );
                if ui.button("Add").clicked()
                    && !self.new_dock_label.trim().is_empty()
                    && !self.new_dock_cmd.trim().is_empty()
                {
                    let label = self.new_dock_label.trim().to_string();
                    let cmd = self.new_dock_cmd.trim().to_string();
                    self.dock.pin_item(module_dock::DockItem {
                        id: label.to_ascii_lowercase().replace(' ', "-"),
                        label,
                        command: cmd,
                        color_hex: self.config.theme.accent_hex.clone(),
                        running: false,
                        pinned: true,
                    });
                    self.new_dock_label.clear();
                    self.new_dock_cmd.clear();
                }
            });
            ui.separator();
            ui.label(format!(
                "Top Bar Slots  L: [{}]  C: [{}]  R: [{}]",
                self.top_bar.left.join(", "),
                self.top_bar.center.join(", "),
                self.top_bar.right.join(", "),
            ));
        });
    }

    fn view_widgets(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.studio.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                self.studio.undo();
            }
            if ui
                .add_enabled(self.studio.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                self.studio.redo();
            }
            ui.separator();
            if ui.button("+ Clock").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::Clock));
            }
            if ui.button("+ Vitals").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::SystemVitals));
            }
            if ui.button("+ FFT").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::AudioSpectrum));
            }
            if ui.button("+ Net").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::NetworkSpeed));
            }
            if ui.button("+ Battery").clicked() {
                self.selected_widget_id = Some(self.studio.add_preset(WidgetPreset::BatteryCard));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.config.widgets.snap_to_grid, "Snap to Grid");
            ui.add(egui::Slider::new(&mut self.config.widgets.grid_size, 8.0..=32.0).text("Grid"));
            ui.checkbox(
                &mut self.config.widgets.survive_show_desktop,
                "Win+D Survival",
            );
            ui.checkbox(&mut self.config.widgets.lock_all, "Click-through Lock");
            if let Some(sel_id) = self.selected_widget_id.clone() {
                if ui.button("Duplicate").clicked() {
                    self.selected_widget_id = self.studio.duplicate(&sel_id);
                }
                if ui.button("Lock/Unlock").clicked() {
                    self.studio.toggle_lock(&sel_id);
                }
                if ui.button("Forward").clicked() {
                    self.studio.bring_forward(&sel_id);
                }
                if ui.button("Backward").clicked() {
                    self.studio.send_backward(&sel_id);
                }
                if ui.button("Delete").clicked() {
                    self.studio.delete(&sel_id);
                    self.selected_widget_id = None;
                }
            }
            if ui.button("Export .pgskin").clicked() {
                let out = PargetConfig::default_data_dir()
                    .join("exports")
                    .join("studio-export.pgskin");
                match module_widgets::export_pgskin(
                    &out,
                    "custom.studio-skin",
                    "1.0.0",
                    &self.studio.layout,
                ) {
                    Ok(()) => self.status_toast = Some(format!("Exported {}", out.display())),
                    Err(e) => self.status_toast = Some(format!("Export error: {e}")),
                }
            }
        });

        let (canvas_rect, _) =
            ui.allocate_exact_size(Vec2::new(640.0, 400.0), egui::Sense::hover());
        ui.painter().rect_filled(
            canvas_rect,
            CornerRadius::same(14),
            Color32::from_rgb(13, 17, 29),
        );
        ui.painter().rect_stroke(
            canvas_rect,
            CornerRadius::same(14),
            Stroke::new(1.0, Color32::from_rgb(45, 58, 82)),
            egui::StrokeKind::Inside,
        );

        let guides = self
            .selected_widget_id
            .as_deref()
            .map(|id| detect_alignment_guides(&self.studio.layout.widgets, id, 4.0))
            .unwrap_or_default();
        for g in guides {
            if g.vertical {
                let x = canvas_rect.min.x + g.position;
                ui.painter().line_segment(
                    [
                        Pos2::new(x, canvas_rect.min.y),
                        Pos2::new(x, canvas_rect.max.y),
                    ],
                    Stroke::new(1.0, accent.gamma_multiply(0.5)),
                );
            } else {
                let y = canvas_rect.min.y + g.position;
                ui.painter().line_segment(
                    [
                        Pos2::new(canvas_rect.min.x, y),
                        Pos2::new(canvas_rect.max.x, y),
                    ],
                    Stroke::new(1.0, accent.gamma_multiply(0.5)),
                );
            }
        }

        let snap_on = self.config.widgets.snap_to_grid;
        let grid = self.config.widgets.grid_size;
        let mut clicked_id = None;
        for w in &mut self.studio.layout.widgets {
            if !w.visible {
                continue;
            }
            let min = canvas_rect.min + Vec2::new(w.x, w.y);
            let rect = egui::Rect::from_min_size(min, Vec2::new(w.width, w.height));
            let resp = ui.interact(
                rect,
                ui.make_persistent_id(&w.id),
                egui::Sense::click_and_drag(),
            );
            if resp.clicked() || resp.drag_started() {
                clicked_id = Some(w.id.clone());
            }
            if resp.dragged() && !self.config.widgets.lock_all && !w.locked {
                let delta = resp.drag_delta();
                let (nx, ny) = snap_to_grid(w.x + delta.x, w.y + delta.y, grid, snap_on);
                w.x = nx.clamp(0.0, (canvas_rect.width() - w.width).max(0.0));
                w.y = ny.clamp(0.0, (canvas_rect.height() - w.height).max(0.0));
            }
            let selected = self.selected_widget_id.as_deref() == Some(w.id.as_str());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(12), Color32::from_rgb(26, 34, 54));
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(
                    if selected { 1.8 } else { 1.0 },
                    if selected {
                        accent
                    } else {
                        Color32::from_rgb(64, 78, 108)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            let title = if w.locked {
                format!("{} [locked]", w.title)
            } else {
                w.title.clone()
            };
            ui.painter().text(
                rect.min + Vec2::new(12.0, 12.0),
                egui::Align2::LEFT_TOP,
                title,
                egui::FontId::proportional(13.0),
                Color32::WHITE,
            );
            draw_widget_meters(ui, rect, w, &self.measures, &self.sensors, accent);
        }
        if let Some(id) = clicked_id {
            self.selected_widget_id = Some(id);
        }

        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.heading("Selected Widget Inspector");
                if let Some(sel_id) = self.selected_widget_id.clone()
                    && let Some(w) = self
                        .studio
                        .layout
                        .widgets
                        .iter_mut()
                        .find(|w| w.id == sel_id)
                {
                    ui.horizontal(|ui| {
                        ui.label("Title:");
                        ui.text_edit_singleline(&mut w.title);
                    });
                    egui::ComboBox::from_label("Material")
                        .selected_text(format!("{:?}", w.material))
                        .show_ui(ui, |ui| {
                            for m in [
                                SurfaceMaterial::Transparent,
                                SurfaceMaterial::Blur,
                                SurfaceMaterial::Acrylic,
                                SurfaceMaterial::Mica,
                                SurfaceMaterial::Solid,
                            ] {
                                ui.selectable_value(&mut w.material, m, format!("{m:?}"));
                            }
                        });
                    ui.add(egui::Slider::new(&mut w.opacity, 0.2..=1.0).text("Opacity"));
                    ui.add(egui::Slider::new(&mut w.width, 120.0..=560.0).text("Width"));
                    ui.add(egui::Slider::new(&mut w.height, 64.0..=360.0).text("Height"));
                    ui.checkbox(&mut w.visible, "Visible");
                } else {
                    ui.label("Click any widget on the canvas above to edit properties.");
                }
            });

            card_frame(ui, |ui| {
                ui.heading("Convert External Skin → .pgskin");
                ui.label(
                    RichText::new("Parget runs native .pg* packages only. Convert legacy .ini or .rmskin files into .pgskin format first.")
                        .size(11.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut self.rainmeter_import_path)
                        .hint_text("C:\\Skins\\MySkin.ini or .rmskin")
                        .desired_width(260.0),
                );
                if ui.button("Convert to .pgskin").clicked() {
                    let path = PathBuf::from(self.rainmeter_import_path.trim());
                    let out_dir = PargetConfig::default_data_dir().join("converted");
                    let _ = std::fs::create_dir_all(&out_dir);
                    let is_rmskin = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("rmskin"));
                    if is_rmskin {
                        match import_rainmeter_rmskin(&path) {
                            Ok(items) => {
                                let mut first_out: Option<PathBuf> = None;
                                for (idx, (layout, _)) in items.iter().enumerate() {
                                    let slug = layout.name.to_ascii_lowercase().replace(' ', "-");
                                    let dest = out_dir.join(format!("{slug}.pgskin"));
                                    let id = format!("converted.{slug}-{idx}");
                                    if module_widgets::export_pgskin(&dest, &id, "1.0.0", layout)
                                        .is_ok()
                                        && first_out.is_none()
                                    {
                                        first_out = Some(dest);
                                    }
                                }
                                if let Some(first) = first_out {
                                    self.installer_report = Some(validate_package(&first));
                                    self.installer_path = Some(first);
                                    self.status_toast = Some(format!(
                                        "Converted {} skins to .pgskin in {}",
                                        items.len(),
                                        out_dir.display()
                                    ));
                                } else {
                                    self.status_toast = Some(
                                        "No convertible skin .ini entries found in archive."
                                            .to_string(),
                                    );
                                }
                            }
                            Err(e) => self.status_toast = Some(format!("Convert error: {e}")),
                        }
                    } else {
                        match std::fs::read_to_string(&path) {
                            Ok(ini) => {
                                let name = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("converted");
                                let slug = name.to_ascii_lowercase().replace(' ', "-");
                                let (layout, report) = import_rainmeter_ini(name, &ini);
                                let dest = out_dir.join(format!("{slug}.pgskin"));
                                let id = format!("converted.{slug}");
                                match module_widgets::export_pgskin(&dest, &id, "1.0.0", &layout) {
                                    Ok(()) => {
                                        self.installer_report = Some(validate_package(&dest));
                                        self.installer_path = Some(dest.clone());
                                        self.status_toast = Some(format!(
                                            "Converted ({} measures, {} meters) -> {}",
                                            report.measures_parsed,
                                            report.meters_converted,
                                            dest.display()
                                        ));
                                    }
                                    Err(e) => {
                                        self.status_toast = Some(format!("Export error: {e}"))
                                    }
                                }
                            }
                            Err(e) => self.status_toast = Some(format!("Read error: {e}")),
                        }
                    }
                }
            });
        });
    }

    fn view_wallpapers(&mut self, ui: &mut egui::Ui) {
        let accent = self.accent();
        let mut force_refresh = false;
        card_frame(ui, |ui| {
            ui.heading(format!(
                "Built-in WGSL Shader Library ({} Presets)",
                BUILTIN_SHADERS.len()
            ));
            if let Some(ref session) = self.try_on.clone() {
                ui.horizontal(|ui| {
                    badge_pill(
                        ui,
                        &format!(
                            "Previewing '{}' · reverts to '{}' in {:.0}s",
                            session.preview_wallpaper,
                            session.previous_wallpaper,
                            session.remaining_secs.max(0.0)
                        ),
                        Color32::from_rgb(251, 191, 36),
                    );
                    if ui.button("Keep").clicked() {
                        self.try_on = None;
                        self.status_toast = Some("Kept previewed wallpaper.".to_string());
                    }
                    if ui.button("Revert Now").clicked() {
                        let prev = session.previous_wallpaper.clone();
                        self.active_shader_preset = prev.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{prev}"));
                        self.monitor_wallpapers.set_shader(None, &prev);
                        self.try_on = None;
                        force_refresh = true;
                        self.status_toast = Some(format!("Reverted to '{prev}'."));
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                for s in BUILTIN_SHADERS {
                    if ui
                        .selectable_label(self.active_shader_preset == s.id, s.name)
                        .clicked()
                    {
                        self.active_shader_preset = s.id.to_string();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{}", s.id));
                        self.monitor_wallpapers.set_shader(None, s.id);
                        self.try_on = None;
                        force_refresh = true;
                    }
                }
                if ui.button("Try Next (60s)").clicked() {
                    let prev = self.active_shader_preset.clone();
                    if let Some(next_id) =
                        self.playlist_player.next(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = next_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                        self.monitor_wallpapers.set_shader(None, &next_id);
                        self.try_on = Some(TryOnDesktopSession::start(
                            prev,
                            next_id,
                            TryOnDesktopSession::DEFAULT_DURATION_SECS,
                        ));
                        force_refresh = true;
                    }
                }
            });
            let preview_size = Vec2::new(560.0, 200.0);
            let (rect, resp) = ui.allocate_exact_size(preview_size, egui::Sense::hover());
            if let Some(pos) = resp.hover_pos() {
                self.sim_mouse_x = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0);
                self.sim_mouse_y = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0);
            }
            let now = Instant::now();
            if force_refresh
                || self.shader_preview_tex.is_none()
                || now.duration_since(self.last_shader_preview) >= Duration::from_millis(120)
            {
                self.last_shader_preview = now;
                let t =
                    self.start_time.elapsed().as_secs_f32() * self.config.wallpaper.playback_speed;
                let u = ShaderUniforms::new(
                    192.0,
                    108.0,
                    self.sim_mouse_x,
                    self.sim_mouse_y,
                    t,
                    self.measures.spectrum.as_ref(),
                );
                let raw = render_shader_cpu_image(&self.active_shader_preset, 192, 108, u);
                let img = apply_adjustments(&raw, &self.config.wallpaper.adjustments);
                let color_img = egui::ColorImage::from_rgb(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                if let Some(tex) = &mut self.shader_preview_tex {
                    tex.set(color_img, egui::TextureOptions::LINEAR);
                } else {
                    self.shader_preview_tex = Some(ui.ctx().load_texture(
                        "parget_shader_preview",
                        color_img,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            if let Some(ref tex) = self.shader_preview_tex {
                ui.painter().image(
                    tex.id(),
                    rect,
                    egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(12),
                Stroke::new(1.0, accent.gamma_multiply(0.5)),
                egui::StrokeKind::Inside,
            );
            ui.horizontal_wrapped(|ui| {
                for m in self.monitor_wallpapers.states() {
                    let status = if m.is_paused() { "Paused" } else { "Active" };
                    badge_pill(
                        ui,
                        &format!("{}: {} ({status})", m.monitor_id, m.shader_id),
                        if m.is_paused() {
                            Color32::from_rgb(251, 191, 36)
                        } else {
                            accent
                        },
                    );
                }
            });
        });

        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            card_frame(ui, |ui| {
                ui.heading("Color, Flip & Fit");
                let adj = &mut self.config.wallpaper.adjustments;
                ui.add(egui::Slider::new(&mut adj.brightness, 0.2..=2.0).text("Brightness"));
                ui.add(egui::Slider::new(&mut adj.contrast, 0.2..=2.0).text("Contrast"));
                ui.add(egui::Slider::new(&mut adj.saturation, 0.0..=2.5).text("Saturation"));
                ui.add(egui::Slider::new(&mut adj.hue_shift_deg, -180.0..=180.0).text("Hue °"));
                ui.horizontal(|ui| {
                    ui.checkbox(&mut adj.flip_horizontal, "Flip H");
                    ui.checkbox(&mut adj.flip_vertical, "Flip V");
                });
                egui::ComboBox::from_label("Fit")
                    .selected_text(format!("{:?}", adj.fit))
                    .show_ui(ui, |ui| {
                        for fit in [
                            WallpaperFit::Fill,
                            WallpaperFit::Fit,
                            WallpaperFit::Stretch,
                            WallpaperFit::Center,
                            WallpaperFit::Tile,
                        ] {
                            ui.selectable_value(&mut adj.fit, fit, format!("{fit:?}"));
                        }
                    });
                if ui.button("Reset Adjustments").clicked() {
                    *adj = WallpaperAdjustments::default();
                }
            });

            card_frame(ui, |ui| {
                ui.heading("Playlists & Hotkeys");
                ui.checkbox(
                    &mut self.config.wallpaper.playlist.enabled,
                    "Auto-rotate playlist",
                );
                ui.checkbox(&mut self.config.wallpaper.playlist.shuffle, "Shuffle order");
                ui.add(
                    egui::Slider::new(&mut self.config.wallpaper.playlist.interval_secs, 10..=3600)
                        .text("Interval (s)"),
                );
                ui.horizontal(|ui| {
                    if ui.button("Prev").clicked()
                        && let Some(prev_id) =
                            self.playlist_player.prev(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = prev_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{prev_id}"));
                        self.monitor_wallpapers.set_shader(None, &prev_id);
                    }
                    if ui.button("Next Wallpaper").clicked()
                        && let Some(next_id) =
                            self.playlist_player.next(&self.config.wallpaper.playlist)
                    {
                        self.active_shader_preset = next_id.clone();
                        self.config.wallpaper.active_wallpaper = Some(format!("core.{next_id}"));
                        self.monitor_wallpapers.set_shader(None, &next_id);
                    }
                });
                ui.separator();
                ui.label(
                    RichText::new("Ctrl+Alt+P Pause  ·  Ctrl+Alt+M Mute  ·  Ctrl+Alt+N Next")
                        .size(11.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.checkbox(
                    &mut self.config.wallpaper.match_media_accent,
                    "Match UI accent to active media",
                );
            });
        });

        ui.add_space(10.0);
        card_frame(ui, |ui| {
            ui.heading("Smart Pause, Hybrid GPU & Multi-Monitor");
            ui.horizontal(|ui| {
                ui.label("GPU:");
                ui.selectable_value(
                    &mut self.config.wallpaper.gpu_preference,
                    GpuPreference::Integrated,
                    "Integrated (0% dGPU)",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.gpu_preference,
                    GpuPreference::Auto,
                    "Auto",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.gpu_preference,
                    GpuPreference::Discrete,
                    "Discrete",
                );
            });
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.config.wallpaper.monitor_mode,
                    MultiMonitorMode::Independent,
                    "Per-Display",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.monitor_mode,
                    MultiMonitorMode::Span,
                    "Span",
                );
                ui.selectable_value(
                    &mut self.config.wallpaper.monitor_mode,
                    MultiMonitorMode::Duplicate,
                    "Duplicate",
                );
            });
            ui.add(
                egui::Slider::new(&mut self.config.wallpaper.target_fps, 15..=240)
                    .text("Target FPS"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.wallpaper.playback_speed, 0.25..=4.0)
                    .text("Playback Speed"),
            );
            ui.checkbox(&mut self.config.wallpaper.mute_audio, "Mute Video Audio");
            ui.checkbox(
                &mut self.config.wallpaper.auto_software_fallback,
                "Auto GPU → CPU Software Fallback",
            );
            ui.separator();
            let rules = &mut self.config.wallpaper.smart_pause;
            ui.checkbox(&mut rules.pause_on_fullscreen, "Pause on Fullscreen app");
            ui.checkbox(&mut rules.pause_on_maximized, "Pause on Maximized window");
            ui.checkbox(&mut rules.per_monitor_pause, "Per-monitor pause scope");
            ui.checkbox(
                &mut rules.pause_on_other_audio,
                "Pause on other audio playing",
            );
            ui.checkbox(&mut rules.pause_on_battery, "Pause on Battery power");
            ui.checkbox(&mut rules.pause_on_battery_saver, "Pause on Battery Saver");
            ui.checkbox(&mut rules.pause_on_rdp, "Pause on Remote Desktop (RDP)");
            ui.add(
                egui::Slider::new(&mut rules.gpu_usage_threshold_percent, 0..=100)
                    .text("GPU pause threshold %"),
            );
        });
    }

    fn view_lockscreen(&mut self, ui: &mut egui::Ui) {
        card_frame(ui, |ui| {
            ui.heading("Two-Tier Safe Windows 11 Lockscreen");
            ui.label("Tier 1: Dynamic native lockscreen wallpaper rendered to PNG and applied via WinRT UserProfilePersonalizationSettings (zero LogonUI injection).");
            ui.label("Tier 2: Native parget-saver.scr ambient GPU screensaver with optional LockWorkStation() on wake.");
            ui.separator();
            ui.checkbox(
                &mut self.config.lockscreen.dynamic_wallpaper_enabled,
                "Enable dynamic lockscreen wallpaper",
            );
            ui.checkbox(
                &mut self.config.lockscreen.bake_weather,
                "Bake weather card",
            );
            ui.checkbox(
                &mut self.config.lockscreen.bake_agenda,
                "Bake calendar agenda",
            );
            ui.checkbox(&mut self.config.lockscreen.bake_quote, "Bake quote");
            ui.checkbox(
                &mut self.config.lockscreen.require_password_on_wake,
                "Require password on wake (LockWorkStation)",
            );
            ui.add(
                egui::Slider::new(&mut self.config.lockscreen.saver_idle_minutes, 1..=60)
                    .text("Screensaver idle minutes"),
            );
            if ui.button("Generate Lockscreen Wallpaper PNG").clicked() {
                let out = PargetConfig::default_data_dir().join("lockscreen.png");
                match render_lockscreen_wallpaper(
                    &out,
                    1280,
                    720,
                    &self.config.lockscreen,
                    &LockscreenOverlayContent::default(),
                ) {
                    Ok(()) => self.lockscreen_note = format!("Generated {}", out.display()),
                    Err(e) => self.lockscreen_note = format!("Error: {e}"),
                }
            }
            if !self.lockscreen_note.is_empty() {
                ui.colored_label(self.accent(), &self.lockscreen_note);
            }
        });
    }

    fn view_plugins(&mut self, ui: &mut egui::Ui) {
        ui.heading("Sandboxed Plugin Host (.pgplug — wasmi WASM & Rhai)");
        if ui.button("Re-run Sandbox Plugins").clicked() {
            let peak = self.measures.spectrum.as_ref().map_or(0.0, |s| s.peak);
            self.plugin_outputs = run_all_plugins(&self.plugin_host, &self.measures.sensors, peak);
        }
        ui.add_space(6.0);
        let mut dispatched: Option<(String, String)> = None;
        for out in &self.plugin_outputs {
            card_frame(ui, |ui| {
                ui.label(RichText::new(&out.plugin_id).strong());
                if let Some(action) = render_ui_node(ui, &out.ui, self.accent()) {
                    dispatched = Some((out.plugin_id.clone(), action));
                }
            });
            ui.add_space(6.0);
        }
        if let Some((pid, action)) = dispatched {
            let peak = self.measures.spectrum.as_ref().map_or(0.0, |s| s.peak);
            match self.plugin_host.execute_with_action(
                &pid,
                &self.measures.sensors,
                peak,
                Some(&action),
            ) {
                Ok(updated) => {
                    if let Some(slot) = self.plugin_outputs.iter_mut().find(|o| o.plugin_id == pid)
                    {
                        *slot = updated;
                    }
                    self.status_toast = Some(format!("Plugin {pid}: action '{action}'"));
                }
                Err(e) => self.status_toast = Some(format!("Plugin action error: {e}")),
            }
        }
    }

    fn view_themes(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if ui.button("Obsidian Sky").clicked() {
                self.config.theme = ThemeConfig::default();
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
            if ui.button("OLED Midnight").clicked() {
                self.config.theme = ThemeConfig {
                    name: "OLED Midnight".to_string(),
                    bg_hex: "#000000".to_string(),
                    surface_hex: "#0A0C12".to_string(),
                    accent_hex: "#38BDF8".to_string(),
                    accent_secondary_hex: "#6366F1".to_string(),
                    material: SurfaceMaterial::Solid,
                    ..ThemeConfig::default()
                };
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
            if ui.button("Violet Dusk").clicked() {
                self.config.theme = ThemeConfig {
                    name: "Violet Dusk".to_string(),
                    bg_hex: "#100C1C".to_string(),
                    surface_hex: "#1F1833".to_string(),
                    accent_hex: "#A78BFA".to_string(),
                    accent_secondary_hex: "#F472B6".to_string(),
                    material: SurfaceMaterial::Acrylic,
                    ..ThemeConfig::default()
                };
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
        });
        ui.add_space(8.0);
        card_frame(ui, |ui| {
            ui.heading("Design Tokens (.pgtheme)");
            ui.horizontal(|ui| {
                ui.label("Accent Hex:");
                ui.text_edit_singleline(&mut self.config.theme.accent_hex);
            });
            ui.add(
                egui::Slider::new(&mut self.config.theme.corner_radius, 2.0..=24.0)
                    .text("Corner radius"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.theme.spring_stiffness, 100.0..=600.0)
                    .text("Spring stiffness"),
            );
            ui.add(
                egui::Slider::new(&mut self.config.theme.spring_damping, 10.0..=60.0)
                    .text("Spring damping"),
            );
            if ui.button("Apply Live Theme").clicked() {
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
        });
    }

    fn view_profiles(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let mut load_id = None;
        for p in &self.config.profiles {
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&p.name).size(15.0).strong());
                        ui.label(&p.description);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let active = self.config.active_profile == p.id;
                        if ui
                            .button(if active { "Active" } else { "Activate" })
                            .clicked()
                        {
                            load_id = Some(p.id.clone());
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
        if let Some(id) = load_id
            && self.config.apply_profile(&id).is_ok()
        {
            apply_theme(
                ctx,
                &self.config.theme,
                self.config.accessibility.high_contrast,
            );
            self.status_toast = Some(format!("Activated profile '{id}'"));
        }
    }

    fn view_store(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Search:");
            ui.text_edit_singleline(&mut self.registry_query.text);
            ui.checkbox(&mut self.registry_query.verified_only, "Verified only");
        });
        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.registry_query.kind.is_none(), "All")
                .clicked()
            {
                self.registry_query.kind = None;
            }
            for kind in PackageKind::ALL {
                if ui
                    .selectable_label(self.registry_query.kind == Some(kind), kind.to_string())
                    .clicked()
                {
                    self.registry_query.kind = Some(kind);
                }
            }
        });
        ui.add_space(6.0);
        for entry in self.registry.search(&self.registry_query) {
            card_frame(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("{}  {}", entry.name, entry.kind)).strong());
                        ui.label(&entry.description);
                        ui.label(
                            RichText::new(format!(
                                "by {} · v{} · {} downloads",
                                entry.author, entry.version, entry.downloads
                            ))
                            .size(11.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Queue").clicked() {
                            self.status_toast = Some(format!(
                                "Queued {} from {}",
                                entry.id, self.registry.repository
                            ));
                        }
                    });
                });
            });
            ui.add_space(4.0);
        }
    }

    fn view_diagnostics(&mut self, ui: &mut egui::Ui) {
        let stats = self.pacer.stats();
        card_frame(ui, |ui| {
            ui.heading("Frame Pacer & Performance");
            ui.label(format!("Render state: {:?}", self.pacer.state()));
            ui.label(format!(
                "Avg frame ms: {:.2}  |  p99: {:.2}  |  Dropped: {}",
                stats.avg_frame_ms, stats.p99_frame_ms, stats.dropped_frames
            ));
            ui.label(format!("Backend: {:?}", self.backend));
            ui.label(format!(
                "OS: {}  |  Host: {}",
                self.measures.sensors.os_name, self.measures.sensors.hostname
            ));
        });
        ui.add_space(8.0);
        card_frame(ui, |ui| {
            ui.heading("Updates (Ed25519 + SHA-256 Runtime Verification)");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.config.update_channel,
                    UpdateChannel::Stable,
                    "Stable",
                );
                ui.selectable_value(
                    &mut self.config.update_channel,
                    UpdateChannel::Nightly,
                    "Nightly",
                );
            });
            ui.label(self.localizer.t("updater-up-to-date"));
            ui.label("CI code-signing and Winget automation are intentionally omitted.");
        });
    }

    fn view_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        card_frame(ui, |ui| {
            ui.heading("Identity & Localization");
            ui.label(format!(
                "App: {APP_NAME}  |  Studio: {STUDIO_NAME}  |  Lead: {LEAD_DEVELOPER}"
            ));
            ui.label(format!(
                "Reverse-DNS: {PACKAGE_ID}  |  MSIX Identity: {MSIX_IDENTITY}"
            ));
            ui.horizontal(|ui| {
                ui.label("Locale:");
                for loc in Localizer::supported_locales() {
                    if ui
                        .selectable_label(self.config.locale == *loc, *loc)
                        .clicked()
                    {
                        self.config.locale = (*loc).to_string();
                        self.localizer = Localizer::new(loc);
                        self.config.accessibility.rtl = self.localizer.is_rtl();
                    }
                }
            });
            ui.checkbox(
                &mut self.config.accessibility.reduce_motion,
                "Reduce Motion",
            );
            if ui
                .checkbox(
                    &mut self.config.accessibility.high_contrast,
                    "High Contrast",
                )
                .changed()
            {
                apply_theme(
                    ctx,
                    &self.config.theme,
                    self.config.accessibility.high_contrast,
                );
            }
            ui.separator();
            let mut autostart = self.config.start_on_login;
            if ui
                .checkbox(&mut autostart, "Start Parget when Windows signs in")
                .changed()
            {
                self.config.start_on_login = autostart;
                let exe = std::env::current_exe()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|_| "parget-hub.exe".to_string());
                match win_bridge::set_launch_at_login(autostart, &exe) {
                    Ok(()) => {
                        self.status_toast = Some(if autostart {
                            "Enabled start on Windows sign-in.".to_string()
                        } else {
                            "Disabled start on Windows sign-in.".to_string()
                        });
                    }
                    Err(e) => self.status_toast = Some(format!("Startup registry error: {e}")),
                }
            }
            ui.separator();
            if ui.button("Export Full Suite Backup (.pgpack)").clicked() {
                let out = PargetConfig::default_data_dir()
                    .join("exports")
                    .join("parget-backup.pgpack");
                let skin_toml = toml::to_string_pretty(&self.studio.layout).ok();
                match export_suite_pack(
                    &out,
                    &SuiteBundle {
                        id: "custom.hub-backup",
                        name: "Parget Suite Backup",
                        version: env!("CARGO_PKG_VERSION"),
                        author: LEAD_DEVELOPER,
                        description: "Exported from Parget Control Hub",
                        config: &self.config,
                        skin_toml: skin_toml.as_deref(),
                        shader_wgsl: Some(DEFAULT_AURORA_WGSL),
                        tags: vec!["backup".to_string(), "suite".to_string()],
                    },
                ) {
                    Ok(()) => self.status_toast = Some(format!("Exported {}", out.display())),
                    Err(e) => self.status_toast = Some(format!("Backup error: {e}")),
                }
            }
        });

        if self.config.ui_mode == UiMode::Power {
            ui.add_space(8.0);
            card_frame(ui, |ui| {
                ui.heading("Power Mode — Raw config.toml");
                ui.add(
                    egui::TextEdit::multiline(&mut self.raw_toml_buffer)
                        .code_editor()
                        .desired_rows(12)
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Apply TOML").clicked() {
                    match toml::from_str::<PargetConfig>(&self.raw_toml_buffer) {
                        Ok(parsed) => {
                            if let Err(e) = parsed.validate() {
                                self.status_toast = Some(format!("Validation failed: {e}"));
                            } else {
                                self.config = parsed;
                                apply_theme(
                                    ctx,
                                    &self.config.theme,
                                    self.config.accessibility.high_contrast,
                                );
                                self.status_toast = Some("Applied Power Mode TOML.".to_string());
                            }
                        }
                        Err(e) => self.status_toast = Some(format!("TOML error: {e}")),
                    }
                }
            });
        }
    }

    fn render_palette_modal(&mut self, ctx: &egui::Context) {
        if !self.palette_open {
            return;
        }
        let mut close_palette = false;
        let mut chosen_action: Option<PaletteAction> = None;
        egui::Window::new(self.localizer.t("action-open-palette"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, Vec2::new(0.0, 90.0))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.text_edit_singleline(&mut self.palette_query);
                let q = self.palette_query.trim().to_string();
                if !q.is_empty()
                    && let Ok(val) = eval_expression(&q, &HashMap::new())
                {
                    ui.colored_label(self.accent(), format!("= {val}"));
                }
                ui.separator();
                for item in self.palette_engine.search(&q, 7) {
                    if ui
                        .button(format!("{}  —  {}", item.title, item.subtitle))
                        .clicked()
                    {
                        chosen_action = Some(item.action);
                        close_palette = true;
                    }
                }
                ui.separator();
                if ui.button("Close").clicked() {
                    close_palette = true;
                }
            });

        if let Some(action) = chosen_action {
            match action {
                PaletteAction::LoadProfile { id } => {
                    if self.config.apply_profile(&id).is_ok() {
                        apply_theme(
                            ctx,
                            &self.config.theme,
                            self.config.accessibility.high_contrast,
                        );
                        self.status_toast = Some(format!("Activated profile '{id}'"));
                    }
                }
                PaletteAction::ToggleWallpaper => {
                    self.config.wallpaper.enabled = !self.config.wallpaper.enabled;
                }
                PaletteAction::RestoreTaskbar => {
                    let _ = self.dock.panic_restore();
                    self.status_toast = Some("Stock Windows taskbar restored.".to_string());
                }
                PaletteAction::LockWorkstation => {
                    let _ = win_bridge::lock_workstation();
                }
                PaletteAction::ToggleReduceMotion => {
                    self.config.accessibility.reduce_motion =
                        !self.config.accessibility.reduce_motion;
                }
                PaletteAction::OpenTab { tab } => {
                    self.tab = match tab.as_str() {
                        "widgets" => NavTab::Widgets,
                        "wallpapers" => NavTab::Wallpapers,
                        "store" => NavTab::Store,
                        _ => NavTab::Overview,
                    };
                }
                PaletteAction::LaunchApp { command } => match win_bridge::shell_open(&command) {
                    Ok(()) => self.status_toast = Some(format!("Launched: {command}")),
                    Err(e) => self.status_toast = Some(format!("Launch error: {e}")),
                },
                PaletteAction::OpenUrl { url } => match win_bridge::shell_open(&url) {
                    Ok(()) => self.status_toast = Some(format!("Opened: {url}")),
                    Err(e) => self.status_toast = Some(format!("Open URL error: {e}")),
                },
                PaletteAction::CopyResult { value } => {
                    self.status_toast = Some(format!("Result: {value}"));
                }
            }
        }
        if close_palette {
            self.palette_open = false;
        }
    }

    fn render_installer_modal(&mut self, ctx: &egui::Context) {
        let Some(path) = self.installer_path.clone() else {
            return;
        };
        let mut close = false;
        egui::Window::new(self.localizer.t("installer-title"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(format!("File: {}", path.display()));
                if let Some(ref report) = self.installer_report {
                    if let Some(ref info) = report.info {
                        ui.label(RichText::new(&info.manifest.name).size(16.0).strong());
                        ui.label(format!(
                            "{} · v{} · by {}",
                            info.manifest.kind, info.manifest.version, info.manifest.author
                        ));
                        ui.separator();
                        ui.label(RichText::new(self.localizer.t("installer-permissions")).strong());
                        if info.manifest.capabilities.is_empty() {
                            ui.label("No special permissions requested.");
                        } else {
                            for cap in &info.manifest.capabilities {
                                ui.label(format!(
                                    "• {} ({:?})",
                                    cap.description(),
                                    cap.risk_level()
                                ));
                            }
                        }
                    }
                    for err in &report.errors {
                        ui.colored_label(Color32::from_rgb(248, 113, 113), err);
                    }
                    ui.horizontal(|ui| {
                        if report.valid
                            && ui.button(self.localizer.t("installer-confirm")).clicked()
                        {
                            if let Some(ref info) = report.info {
                                let dest = PargetConfig::default_data_dir()
                                    .join(info.manifest.kind.extension())
                                    .join(&info.manifest.id);
                                match extract_package(&path, &dest) {
                                    Ok(_) => {
                                        self.status_toast =
                                            Some(format!("Installed {}", info.manifest.name))
                                    }
                                    Err(e) => {
                                        self.status_toast = Some(format!("Install error: {e}"))
                                    }
                                }
                            }
                            close = true;
                        }
                        if ui.button(self.localizer.t("action-cancel")).clicked() {
                            close = true;
                        }
                    });
                }
            });
        if close {
            self.installer_path = None;
            self.installer_report = None;
        }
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
                NavTab::Widgets => self.view_widgets(ui),
                NavTab::Wallpapers => self.view_wallpapers(ui),
                NavTab::Lockscreen => self.view_lockscreen(ui),
                NavTab::Plugins => self.view_plugins(ui),
                NavTab::Themes => self.view_themes(ui, &ctx),
                NavTab::Profiles => self.view_profiles(ui, &ctx),
                NavTab::Store => self.view_store(ui),
                NavTab::Diagnostics => self.view_diagnostics(ui),
                NavTab::Settings => self.view_settings(ui, &ctx),
            });
        });

        self.render_palette_modal(&ctx);
        self.render_installer_modal(&ctx);
    }
}

fn card_frame(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::group(ui.style())
        .fill(Color32::from_rgb(20, 26, 42))
        .stroke(Stroke::new(1.0, Color32::from_rgb(43, 55, 78)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(12.0)
        .show(ui, add_contents);
}

fn badge_pill(ui: &mut egui::Ui, label: &str, color: Color32) {
    Frame::NONE
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(11.0).color(color));
        });
}

fn metric_card(ui: &mut egui::Ui, title: &str, value: &str, sub: &str, color: Color32) {
    Frame::NONE
        .fill(Color32::from_rgb(22, 29, 46))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_width(148.0);
            ui.label(
                RichText::new(title)
                    .size(11.5)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.label(RichText::new(value).size(20.0).strong().color(color));
            ui.label(
                RichText::new(sub)
                    .size(11.0)
                    .color(Color32::from_rgb(148, 163, 184)),
            );
        });
}

fn draw_widget_meters(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    widget: &WidgetInstance,
    measures: &MeasureRegistry,
    sensors: &SensorCollector,
    accent: Color32,
) {
    let mut y = rect.min.y + 36.0;
    for meter in &widget.meters {
        match meter {
            MeterKind::Text {
                prefix,
                measure,
                font_size,
            } => {
                let val = measures.evaluate(measure);
                ui.painter().text(
                    Pos2::new(rect.min.x + 12.0, y),
                    egui::Align2::LEFT_TOP,
                    format!("{prefix}{}", val.formatted),
                    egui::FontId::proportional((*font_size).min(28.0)),
                    Color32::WHITE,
                );
                y += font_size.min(28.0) + 6.0;
            }
            MeterKind::ArcGauge {
                label,
                measure,
                accent_hex,
            } => {
                let val = measures.evaluate(measure);
                let col = hex_color(accent_hex, accent);
                let frac = (val.numeric / 100.0).clamp(0.0, 1.0) as f32;
                let radius = 16.0_f32;
                let center = Pos2::new(rect.min.x + 28.0, y + 18.0);
                // Background ring track.
                ui.painter().circle_stroke(
                    center,
                    radius,
                    Stroke::new(3.5, Color32::from_rgb(16, 22, 36)),
                );
                // Active arc polyline (24 segments from -90 deg clockwise).
                let segs = 24usize;
                let active_segs = ((segs as f32 * frac).round() as usize).max(1);
                let mut pts = Vec::with_capacity(active_segs + 1);
                for i in 0..=active_segs {
                    let a = -std::f32::consts::FRAC_PI_2
                        + (i as f32 / segs as f32) * std::f32::consts::TAU;
                    pts.push(Pos2::new(
                        center.x + a.cos() * radius,
                        center.y + a.sin() * radius,
                    ));
                }
                ui.painter()
                    .add(egui::Shape::line(pts, Stroke::new(3.5, col)));
                ui.painter().text(
                    Pos2::new(rect.min.x + 56.0, y + 11.0),
                    egui::Align2::LEFT_TOP,
                    format!("{label}: {}", val.formatted),
                    egui::FontId::proportional(12.5),
                    Color32::from_rgb(226, 232, 240),
                );
                y += 42.0;
            }
            MeterKind::BarGraph {
                label,
                measure,
                accent_hex,
            } => {
                let val = measures.evaluate(measure);
                let col = hex_color(accent_hex, accent);
                let bar_w = (rect.width() - 24.0).max(20.0);
                let frac = (val.numeric / 100.0).clamp(0.0, 1.0) as f32;
                ui.painter().text(
                    Pos2::new(rect.min.x + 12.0, y),
                    egui::Align2::LEFT_TOP,
                    format!("{label}: {}", val.formatted),
                    egui::FontId::proportional(11.5),
                    Color32::from_rgb(203, 213, 225),
                );
                let bar_rect = egui::Rect::from_min_size(
                    Pos2::new(rect.min.x + 12.0, y + 16.0),
                    Vec2::new(bar_w, 8.0),
                );
                ui.painter().rect_filled(
                    bar_rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(12, 16, 28),
                );
                let fill_rect =
                    egui::Rect::from_min_size(bar_rect.min, Vec2::new(bar_w * frac, 8.0));
                ui.painter()
                    .rect_filled(fill_rect, CornerRadius::same(4), col);
                y += 34.0;
            }
            MeterKind::Histogram { series, accent_hex } => {
                let col = hex_color(accent_hex, accent);
                let samples = if series == "mem" {
                    sensors.mem_history()
                } else {
                    sensors.cpu_history()
                };
                let hist_w = (rect.width() - 24.0).max(32.0);
                let hist_h = (rect.max.y - y - 10.0).clamp(18.0, 48.0);
                let hist_rect = egui::Rect::from_min_size(
                    Pos2::new(rect.min.x + 12.0, y),
                    Vec2::new(hist_w, hist_h),
                );
                ui.painter().rect_filled(
                    hist_rect,
                    CornerRadius::same(6),
                    Color32::from_rgb(12, 16, 28),
                );
                if samples.len() >= 2 {
                    let pts: Vec<Pos2> = samples
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            let fx = i as f32 / (samples.len() - 1) as f32;
                            let fy = 1.0 - (v / 100.0).clamp(0.0, 1.0);
                            Pos2::new(hist_rect.min.x + fx * hist_w, hist_rect.min.y + fy * hist_h)
                        })
                        .collect();
                    ui.painter()
                        .add(egui::Shape::line(pts, Stroke::new(1.8, col)));
                }
                y += hist_h + 8.0;
            }
            MeterKind::AudioBars {
                band_count,
                accent_hex,
            } => {
                let col = hex_color(accent_hex, accent);
                if let Some(ref spec) = measures.spectrum {
                    let count = (*band_count).min(spec.bands.len()).max(1);
                    let bw = ((rect.width() - 24.0) / count as f32).max(2.0);
                    let max_h = (rect.max.y - y - 10.0).max(16.0);
                    for (i, amp) in spec.bands.iter().take(count).enumerate() {
                        let bh = (amp * max_h).max(3.0);
                        let br = egui::Rect::from_min_size(
                            Pos2::new(rect.min.x + 12.0 + i as f32 * bw, y + max_h - bh),
                            Vec2::new((bw - 2.0).max(1.5), bh),
                        );
                        ui.painter().rect_filled(br, CornerRadius::same(2), col);
                    }
                }
            }
            _ => {}
        }
    }
}

fn render_ui_node(ui: &mut egui::Ui, node: &UiNode, accent: Color32) -> Option<String> {
    match node {
        UiNode::Column { children, .. } => {
            let mut clicked = None;
            for child in children {
                if let Some(act) = render_ui_node(ui, child, accent) {
                    clicked = Some(act);
                }
            }
            clicked
        }
        UiNode::Row { children, .. } => {
            let mut clicked = None;
            ui.horizontal(|ui| {
                for child in children {
                    if let Some(act) = render_ui_node(ui, child, accent) {
                        clicked = Some(act);
                    }
                }
            });
            clicked
        }
        UiNode::Text { value, .. } => {
            ui.label(value);
            None
        }
        UiNode::Badge { label, color_hex } => {
            badge_pill(ui, label, hex_color(color_hex, accent));
            None
        }
        UiNode::Progress {
            label,
            value,
            color_hex,
        } => {
            let col = hex_color(color_hex, accent);
            ui.add(
                egui::ProgressBar::new(value.clamp(0.0, 1.0))
                    .text(label)
                    .fill(col),
            );
            None
        }
        UiNode::Button { label, action } => ui.button(label).clicked().then(|| action.clone()),
        UiNode::Divider => {
            ui.separator();
            None
        }
    }
}

fn register_builtin_demo_plugins(host: &mut PluginHost) {
    let rhai_src = r##"
if action_name() == "toggle_focus" {
    if state_get("focus") == "on" {
        state_set("focus", "off");
    } else {
        state_set("focus", "on");
    }
}
let focus = state_get("focus");
let cpu = get_cpu();
let ram = get_ram();
ui_badge(if focus == "on" { "Deep Focus ON" } else { "Rhai Sandbox" }, "#38BDF8");
ui_progress("CPU", cpu / 100.0, "#38BDF8");
ui_progress("RAM", ram / 100.0, "#818CF8");
ui_divider();
ui_button(if focus == "on" { "End Focus Session" } else { "Start Focus Session" }, "toggle_focus");
"##;
    host.register(LoadedPlugin {
        manifest: PackageManifest {
            kind: PackageKind::Plug,
            id: "core.focus-companion".to_string(),
            name: "Focus Companion".to_string(),
            version: "1.0.0".to_string(),
            author: LEAD_DEVELOPER.to_string(),
            description: "Built-in Rhai plugin".to_string(),
            license: "MIT".to_string(),
            entry: "plugin.rhai".to_string(),
            preview: None,
            min_parget_version: None,
            capabilities: vec![Capability::ReadSensors],
            settings: vec![],
            tags: vec![],
        },
        runtime: PluginRuntime::Rhai,
        payload: rhai_src.as_bytes().to_vec(),
        grants: CapabilityGrantSet::from_iter([Capability::ReadSensors]),
        enabled: true,
    });

    let wat_src = r#"
(module
  (func (export "parget_api_version") (result i32) (i32.const 1))
  (func (export "parget_render_metric") (param i32) (result i32)
    (local.get 0))
)
"#;
    host.register(LoadedPlugin {
        manifest: PackageManifest {
            kind: PackageKind::Plug,
            id: "core.wasm-meter".to_string(),
            name: "WASM CPU Meter".to_string(),
            version: "1.0.0".to_string(),
            author: STUDIO_NAME.to_string(),
            description: "Built-in fuel-metered WASM plugin".to_string(),
            license: "MIT".to_string(),
            entry: "plugin.wat".to_string(),
            preview: None,
            min_parget_version: None,
            capabilities: vec![Capability::ReadSensors],
            settings: vec![],
            tags: vec![],
        },
        runtime: PluginRuntime::Wasm,
        payload: wat_src.as_bytes().to_vec(),
        grants: CapabilityGrantSet::from_iter([Capability::ReadSensors]),
        enabled: true,
    });
}

fn run_all_plugins(
    host: &PluginHost,
    sensors: &data_engine::SensorSnapshot,
    fft_peak: f32,
) -> Vec<PluginOutput> {
    host.list()
        .iter()
        .filter_map(|p| host.execute(&p.manifest.id, sensors, fft_peak).ok())
        .collect()
}
