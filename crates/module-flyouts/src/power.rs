//! Keyboard-first native Power Menu Flyout state machine, layout math,
//! separate blur/transparency surface computation, and safe action execution.

use parget_core::{PowerAction, PowerFlyoutConfig};
use win_bridge::PowerActionKind;

/// Outcome of activating a selected power action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerActivateOutcome {
    /// Menu needs user confirmation before executing this action.
    NeedsConfirmation(PowerAction),
    /// Preview-only mode simulated the action without touching OS power state.
    Previewed(PowerAction),
    /// Real action was dispatched via `win-bridge`.
    Executed(PowerAction),
}

/// Interactive state machine for the native Power Menu Flyout.
#[derive(Debug, Clone, Default)]
pub struct PowerFlyoutController {
    /// Whether the flyout is currently visible.
    pub open: bool,
    /// Index into `visible_actions(cfg)`.
    pub selected_index: usize,
    /// Action awaiting explicit confirmation (e.g., Restart / Shut down).
    pub pending_confirmation: Option<PowerAction>,
    /// True if surface state is kept warm in memory (`keep_loaded = true`).
    pub prewarmed: bool,
    /// Last user-visible feedback message (or error).
    pub last_status: Option<String>,
}

impl PowerFlyoutController {
    /// Opens the flyout and pre-selects `cfg.default_action` when visible.
    pub fn show(&mut self, cfg: &PowerFlyoutConfig) {
        self.open = true;
        self.pending_confirmation = None;
        self.prewarmed = true;
        let visible = visible_actions(cfg);
        self.selected_index = visible
            .iter()
            .position(|&a| a == cfg.default_action)
            .unwrap_or(0);
    }

    /// Closes the flyout, releasing warm state when `cfg.keep_loaded` is false.
    pub fn hide(&mut self, cfg: &PowerFlyoutConfig) {
        self.open = false;
        self.pending_confirmation = None;
        if !cfg.keep_loaded {
            self.prewarmed = false;
        }
    }

    /// Toggles flyout visibility.
    pub fn toggle(&mut self, cfg: &PowerFlyoutConfig) {
        if self.open {
            self.hide(cfg);
        } else {
            self.show(cfg);
        }
    }

    /// Syncs lifecycle memory preference immediately.
    pub fn sync_lifecycle(&mut self, cfg: &PowerFlyoutConfig) {
        if cfg.keep_loaded {
            self.prewarmed = true;
        } else if !self.open {
            self.prewarmed = false;
        }
    }

    /// Moves selection forward (wrapping around).
    pub fn select_next(&mut self, cfg: &PowerFlyoutConfig) {
        let len = visible_actions(cfg).len();
        if len > 0 {
            self.selected_index = (self.selected_index + 1) % len;
        }
    }

    /// Moves selection backward (wrapping around).
    pub fn select_prev(&mut self, cfg: &PowerFlyoutConfig) {
        let len = visible_actions(cfg).len();
        if len > 0 {
            self.selected_index = if self.selected_index == 0 {
                len - 1
            } else {
                self.selected_index - 1
            };
        }
    }

    /// Activates the currently highlighted action, respecting confirmation and preview safety gates.
    pub fn activate_selected(&mut self, cfg: &PowerFlyoutConfig) -> Option<PowerActivateOutcome> {
        let actions = visible_actions(cfg);
        let action = *actions.get(self.selected_index)?;
        Some(self.request_action(action, cfg))
    }

    /// Requests a specific action, honoring confirmation prompts and `preview_only`.
    pub fn request_action(
        &mut self,
        action: PowerAction,
        cfg: &PowerFlyoutConfig,
    ) -> PowerActivateOutcome {
        if needs_confirmation(action, cfg) && !cfg.preview_only {
            self.pending_confirmation = Some(action);
            return PowerActivateOutcome::NeedsConfirmation(action);
        }
        self.dispatch_action(action, cfg)
    }

    /// Confirms the pending action and runs it (or simulates in `preview_only`).
    pub fn confirm_pending(&mut self, cfg: &PowerFlyoutConfig) -> Option<PowerActivateOutcome> {
        let action = self.pending_confirmation.take()?;
        Some(self.dispatch_action(action, cfg))
    }

    /// Cancels any active confirmation prompt without closing the menu.
    pub fn cancel_pending(&mut self) {
        self.pending_confirmation = None;
    }

    fn dispatch_action(
        &mut self,
        action: PowerAction,
        cfg: &PowerFlyoutConfig,
    ) -> PowerActivateOutcome {
        if cfg.preview_only {
            self.last_status = Some(format!(
                "Preview mode: '{}' simulated safely.",
                action.label()
            ));
            self.hide(cfg);
            return PowerActivateOutcome::Previewed(action);
        }
        match win_bridge::execute_power_action(to_bridge_kind(action)) {
            Ok(()) => {
                self.last_status = Some(format!("Triggered '{}'.", action.label()));
                self.hide(cfg);
                PowerActivateOutcome::Executed(action)
            }
            Err(e) => {
                self.last_status = Some(format!("Failed '{}': {e}", action.label()));
                PowerActivateOutcome::Previewed(action)
            }
        }
    }
}

/// Returns ordered visible actions after applying `hidden_actions`.
#[must_use]
pub fn visible_actions(cfg: &PowerFlyoutConfig) -> Vec<PowerAction> {
    let mut out: Vec<PowerAction> = cfg
        .action_order
        .iter()
        .copied()
        .filter(|a| !cfg.hidden_actions.contains(a))
        .collect();
    if out.is_empty() {
        out.push(PowerAction::Lock);
    }
    out
}

/// Moves an action up or down in `cfg.action_order`.
pub fn reorder_action(cfg: &mut PowerFlyoutConfig, action: PowerAction, move_forward: bool) {
    if !cfg.action_order.contains(&action) {
        cfg.action_order.push(action);
    }
    if let Some(idx) = cfg.action_order.iter().position(|&a| a == action) {
        if move_forward && idx + 1 < cfg.action_order.len() {
            cfg.action_order.swap(idx, idx + 1);
        } else if !move_forward && idx > 0 {
            cfg.action_order.swap(idx, idx - 1);
        }
    }
}

/// Toggles whether an action is hidden from the Power Menu Flyout.
pub fn toggle_action_hidden(cfg: &mut PowerFlyoutConfig, action: PowerAction) {
    if let Some(pos) = cfg.hidden_actions.iter().position(|&a| a == action) {
        cfg.hidden_actions.remove(pos);
        if !cfg.action_order.contains(&action) {
            cfg.action_order.push(action);
        }
    } else if visible_actions(cfg).len() > 1 {
        cfg.hidden_actions.push(action);
    }
}

/// Checks whether a given action requires confirmation under `cfg`.
#[must_use]
pub const fn needs_confirmation(action: PowerAction, cfg: &PowerFlyoutConfig) -> bool {
    match action {
        PowerAction::Shutdown => cfg.confirm_shutdown,
        PowerAction::Restart | PowerAction::RestartToUefi => cfg.confirm_restart,
        PowerAction::SignOut => cfg.confirm_sign_out,
        PowerAction::Hibernate => cfg.confirm_hibernate,
        PowerAction::Lock | PowerAction::Sleep | PowerAction::SwitchUser => false,
    }
}

/// Computes readable background fill opacity (`0.0..=1.0`) treating blur and transparency separately.
///
/// - High contrast always forces `1.0` (fully opaque).
/// - With blur enabled, mid transparency (`0.5`) yields strong frosted readability (~`0.55`).
/// - Without blur, fill opacity rises automatically (~`0.825` at `0.5`) so text stays legible.
#[must_use]
pub fn compute_surface_alpha(transparency: f32, blur_enabled: bool, high_contrast: bool) -> f32 {
    if high_contrast {
        return 1.0;
    }
    let t = transparency.clamp(0.0, 1.0);
    if blur_enabled {
        (1.0 - t * 0.90).clamp(0.10, 1.0)
    } else {
        (1.0 - t * 0.35).clamp(0.65, 1.0)
    }
}

/// Maps `parget_core::PowerAction` to `win_bridge::PowerActionKind`.
#[must_use]
pub const fn to_bridge_kind(action: PowerAction) -> PowerActionKind {
    match action {
        PowerAction::Lock => PowerActionKind::Lock,
        PowerAction::Sleep => PowerActionKind::Sleep,
        PowerAction::Hibernate => PowerActionKind::Hibernate,
        PowerAction::Restart => PowerActionKind::Restart,
        PowerAction::Shutdown => PowerActionKind::Shutdown,
        PowerAction::SignOut => PowerActionKind::SignOut,
        PowerAction::RestartToUefi => PowerActionKind::RestartToUefi,
        PowerAction::SwitchUser => PowerActionKind::SwitchUser,
    }
}
