#![forbid(unsafe_code)]
//! Glass Dock (spring magnification), Modern Taskbar, Top Status Bar, and
//! TranslucentTB-style context-aware surface state resolution.

use anim_engine::{Spring, SpringConfig};
use data_engine::WorkspaceInfo;
use parget_core::{DockConfig, DockMode, SurfaceMaterial};
use serde::{Deserialize, Serialize};
use win_bridge::{AppBarEdge, ForegroundAppInfo, PowerStatus, Rect, TaskbarGuard, WinBridgeResult};

/// Context snapshot driving dynamic surface appearance (TranslucentTB parity).
#[derive(Debug, Clone, Default)]
pub struct TaskbarContext {
    /// Foreground window info, if any.
    pub foreground: Option<ForegroundAppInfo>,
    /// System power state.
    pub power: Option<PowerStatus>,
}

/// Pinned or running icon entry inside the Dock / Taskbar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockItem {
    /// Unique app ID.
    pub id: String,
    /// Display name.
    pub label: String,
    /// Launch command / executable.
    pub command: String,
    /// Accent color hex for geometric badge rendering.
    pub color_hex: String,
    /// True if currently running.
    pub running: bool,
    /// True if pinned by the user.
    pub pinned: bool,
}

/// Animated runtime state for a Dock item.
#[derive(Debug, Clone)]
pub struct DockItemState {
    /// Static item metadata.
    pub item: DockItem,
    /// Animated magnification scale (`1.0..=max_scale`).
    pub scale: Spring,
}

/// Controller for Glass Dock, Modern Taskbar, and Top Status Bar.
pub struct DockController {
    /// Ordered dock entries.
    pub items: Vec<DockItemState>,
    /// Active tiling window manager workspaces (GlazeWM / Komorebi).
    pub workspaces: Vec<WorkspaceInfo>,
    /// Active RAII guard if stock Windows taskbar is hidden.
    guard: Option<TaskbarGuard>,
    /// Currently resolved surface material.
    pub active_material: SurfaceMaterial,
    /// Reserved AppBar rectangle, if active.
    pub reserved_rect: Option<Rect>,
    /// Auto-hide dock behind screen edge when not hovered or when a fullscreen window is active.
    pub auto_hide: bool,
    /// True when the cursor is near the dock's trigger edge.
    pub edge_hovered: bool,
    /// Smooth spring reveal factor (`0.0` hidden, `1.0` fully visible).
    pub reveal: Spring,
}

impl std::fmt::Debug for DockController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DockController")
            .field("item_count", &self.items.len())
            .field("active_material", &self.active_material)
            .field("hiding_stock_taskbar", &self.guard.is_some())
            .field("auto_hide", &self.auto_hide)
            .field("reveal", &self.reveal.value)
            .finish()
    }
}

impl Default for DockController {
    fn default() -> Self {
        let cfg = SpringConfig::dock_magnify();
        let defaults = [
            ("files", "Explorer", "explorer.exe", "#38BDF8", true),
            ("term", "Terminal", "wt.exe", "#818CF8", true),
            ("browser", "Browser", "msedge.exe", "#34D399", true),
            ("code", "Editor", "code.exe", "#60A5FA", true),
            ("music", "Music", "spotify.exe", "#F472B6", false),
            ("settings", "Settings", "ms-settings:", "#94A3B8", false),
        ];
        let items = defaults
            .into_iter()
            .map(|(id, label, cmd, color, running)| DockItemState {
                item: DockItem {
                    id: id.to_string(),
                    label: label.to_string(),
                    command: cmd.to_string(),
                    color_hex: color.to_string(),
                    running,
                    pinned: true,
                },
                scale: Spring::new(1.0, cfg),
            })
            .collect();
        Self {
            items,
            workspaces: Vec::new(),
            guard: None,
            active_material: SurfaceMaterial::Acrylic,
            reserved_rect: None,
            auto_hide: false,
            edge_hovered: false,
            reveal: Spring::new(1.0, cfg),
        }
    }
}

impl DockController {
    /// Resolves TranslucentTB-style context-aware surface material.
    #[must_use]
    pub fn resolve_material(&mut self, cfg: &DockConfig, ctx: &TaskbarContext) -> SurfaceMaterial {
        let mat = if ctx.power.as_ref().is_some_and(|p| p.on_battery) {
            cfg.materials.on_battery
        } else if ctx.foreground.as_ref().is_some_and(|f| f.is_start_menu) {
            cfg.materials.start_open
        } else if ctx.foreground.as_ref().is_some_and(|f| f.is_maximized) {
            cfg.materials.maximized
        } else {
            cfg.materials.desktop
        };
        self.active_material = mat;
        mat
    }

    /// Computes smooth macOS-style cosine magnification targets for each dock icon.
    pub fn update_hover(&mut self, cursor_item_index: Option<f32>, max_magnification: f32) {
        let max_mag = max_magnification.clamp(1.0, 2.2);
        let radius = 2.4_f32;
        for (idx, entry) in self.items.iter_mut().enumerate() {
            let target = match cursor_item_index {
                Some(cursor) => {
                    let dist = (idx as f32 - cursor).abs();
                    if dist >= radius {
                        1.0
                    } else {
                        let falloff = 0.5 * (1.0 + (std::f32::consts::PI * dist / radius).cos());
                        1.0 + (max_mag - 1.0) * falloff
                    }
                }
                None => 1.0,
            };
            entry.scale.set_target(target);
        }
    }

    /// Sets whether cursor is hovering the screen edge for auto-hide reveal.
    pub fn set_edge_hovered(&mut self, hovered: bool, fullscreen_active: bool) {
        self.edge_hovered = hovered;
        let should_show = !self.auto_hide || hovered || !fullscreen_active;
        self.reveal.set_target(if should_show { 1.0 } else { 0.0 });
    }

    /// Advances all magnification and reveal springs. Returns `true` if still animating.
    pub fn tick(&mut self, dt_secs: f32, reduce_motion: bool) -> bool {
        let mut active = self.reveal.tick(dt_secs, reduce_motion);
        for entry in &mut self.items {
            active |= entry.scale.tick(dt_secs, reduce_motion);
        }
        active
    }

    /// Returns the `SHAppBarMessage` edge corresponding to `DockMode`.
    #[must_use]
    pub const fn appbar_edge(mode: DockMode) -> AppBarEdge {
        match mode {
            DockMode::TopBar => AppBarEdge::Top,
            DockMode::GlassDock | DockMode::ModernTaskbar => AppBarEdge::Bottom,
        }
    }

    /// Reserves AppBar screen space when enabled.
    pub fn apply_appbar(&mut self, cfg: &DockConfig) -> WinBridgeResult<Option<Rect>> {
        if !cfg.enabled || !cfg.reserve_appbar_space {
            let _ = win_bridge::release_appbar();
            self.reserved_rect = None;
            return Ok(None);
        }
        let thickness = match cfg.mode {
            DockMode::TopBar => 36,
            DockMode::ModernTaskbar => 48,
            DockMode::GlassDock => (cfg.icon_size + 24.0).round() as i32,
        };
        let rect = win_bridge::reserve_appbar(Self::appbar_edge(cfg.mode), thickness)?;
        self.reserved_rect = Some(rect);
        Ok(Some(rect))
    }

    /// Syncs stock taskbar hiding strictly behind an RAII [`TaskbarGuard`].
    pub fn sync_stock_taskbar_guard(&mut self, should_hide: bool) -> WinBridgeResult<()> {
        if should_hide && self.guard.is_none() {
            let guard = win_bridge::hide_stock_taskbar_guarded()?;
            self.guard = Some(guard);
        } else if !should_hide && let Some(guard) = self.guard.take() {
            guard.restore_now()?;
        }
        Ok(())
    }

    /// Immediately restores stock Windows taskbar (`Ctrl+Alt+Shift+R`).
    pub fn panic_restore(&mut self) -> WinBridgeResult<()> {
        if let Some(guard) = self.guard.take() {
            guard.restore_now()?;
        } else {
            win_bridge::restore_stock_taskbar_raw()?;
        }
        let _ = win_bridge::release_appbar();
        self.reserved_rect = None;
        Ok(())
    }

    /// Maps Parget's resolved [`SurfaceMaterial`] to Windows `TaskbarAppearance`
    /// and pushes it through `win_bridge::apply_taskbar_appearance`.
    pub fn apply_translucent_taskbar(
        &mut self,
        cfg: &DockConfig,
        ctx: &TaskbarContext,
    ) -> WinBridgeResult<win_bridge::TaskbarAppearance> {
        let mat = self.resolve_material(cfg, ctx);
        let appearance = match mat {
            SurfaceMaterial::Transparent => win_bridge::TaskbarAppearance {
                state: win_bridge::TaskbarAccentState::Clear,
                tint_argb: 0x00_00_00_00,
            },
            SurfaceMaterial::Blur => win_bridge::TaskbarAppearance {
                state: win_bridge::TaskbarAccentState::BlurBehind,
                tint_argb: 0x66_0E_10_14,
            },
            SurfaceMaterial::Acrylic | SurfaceMaterial::Mica => win_bridge::TaskbarAppearance {
                state: win_bridge::TaskbarAccentState::AcrylicBlurBehind,
                tint_argb: 0x88_12_16_20,
            },
            SurfaceMaterial::Solid => win_bridge::TaskbarAppearance {
                state: win_bridge::TaskbarAccentState::Opaque,
                tint_argb: 0xFF_0E_10_14,
            },
        };
        win_bridge::apply_taskbar_appearance(appearance)?;
        Ok(appearance)
    }

    /// Pins a new item onto the Dock (deduplicated by `id`).
    pub fn pin_item(&mut self, item: DockItem) {
        if !self.items.iter().any(|e| e.item.id == item.id) {
            self.items.push(DockItemState {
                item,
                scale: Spring::new(1.0, SpringConfig::dock_magnify()),
            });
        }
    }

    /// Unpins / removes a dock item by ID.
    pub fn unpin_item(&mut self, item_id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|e| e.item.id != item_id);
        self.items.len() < before
    }

    /// Moves a dock item left or right by one position.
    pub fn reorder_item(&mut self, item_id: &str, move_right: bool) {
        if let Some(idx) = self.items.iter().position(|e| e.item.id == item_id) {
            if move_right && idx + 1 < self.items.len() {
                self.items.swap(idx, idx + 1);
            } else if !move_right && idx > 0 {
                self.items.swap(idx, idx - 1);
            }
        }
    }
}

/// Configurable module slots for the YASB-style Top Status Bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopBarLayout {
    /// Left-aligned modules (e.g., `workspaces`, `window_title`).
    pub left: Vec<String>,
    /// Center-aligned modules (e.g., `clock`, `media`).
    pub center: Vec<String>,
    /// Right-aligned modules (e.g., `cpu_ram`, `network`, `battery`, `tray`).
    pub right: Vec<String>,
}

impl Default for TopBarLayout {
    fn default() -> Self {
        Self {
            left: vec!["workspaces".to_string(), "window_title".to_string()],
            center: vec!["media".to_string(), "clock".to_string()],
            right: vec![
                "cpu_ram".to_string(),
                "network".to_string(),
                "battery".to_string(),
                "tray".to_string(),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_material_switches_properly() {
        let mut dock = DockController::default();
        let cfg = DockConfig::default();

        let desktop = TaskbarContext::default();
        assert_eq!(
            dock.resolve_material(&cfg, &desktop),
            SurfaceMaterial::Transparent
        );

        let battery = TaskbarContext {
            power: Some(PowerStatus {
                on_battery: true,
                battery_saver: false,
                battery_percent: Some(50),
                is_remote_session: false,
            }),
            foreground: None,
        };
        assert_eq!(
            dock.resolve_material(&cfg, &battery),
            SurfaceMaterial::Solid
        );
    }

    #[test]
    fn magnification_peaks_at_hovered_item() {
        let mut dock = DockController::default();
        dock.update_hover(Some(2.0), 1.6);
        assert!(dock.items[2].scale.target > dock.items[1].scale.target);
        assert!(dock.items[1].scale.target > dock.items[0].scale.target);
        assert!((dock.items[2].scale.target - 1.6).abs() < 0.001);
    }

    #[test]
    fn dock_guard_restores_stock_taskbar() {
        let mut dock = DockController::default();
        dock.sync_stock_taskbar_guard(true).expect("hide");
        assert!(win_bridge::is_taskbar_hidden());
        dock.panic_restore().expect("restore");
        assert!(!win_bridge::is_taskbar_hidden());
    }

    #[test]
    fn dock_pin_reorder_and_translucent_tb_mapping() {
        let mut dock = DockController::default();
        let count = dock.items.len();
        dock.pin_item(DockItem {
            id: "calc".to_string(),
            label: "Calculator".to_string(),
            command: "calc.exe".to_string(),
            color_hex: "#38BDF8".to_string(),
            running: false,
            pinned: true,
        });
        assert_eq!(dock.items.len(), count + 1);
        dock.reorder_item("calc", false);
        assert_eq!(dock.items[count - 1].item.id, "calc");
        assert!(dock.unpin_item("calc"));

        let app = dock
            .apply_translucent_taskbar(&DockConfig::default(), &TaskbarContext::default())
            .expect("accent");
        assert_eq!(app.state, win_bridge::TaskbarAccentState::Clear);
    }

    #[test]
    fn dock_auto_hide_reveals_on_edge_hover() {
        let mut dock = DockController {
            auto_hide: true,
            ..Default::default()
        };
        dock.set_edge_hovered(false, true);
        for _ in 0..60 {
            dock.tick(0.05, false);
        }
        assert!(dock.reveal.value < 0.05);
        dock.set_edge_hovered(true, true);
        for _ in 0..60 {
            dock.tick(0.05, false);
        }
        assert!(dock.reveal.value > 0.95);
    }
}
