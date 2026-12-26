#![forbid(unsafe_code)]
//! Native keyboard-first Power Menu Flyout and transient system indicator flyouts
//! (Volume, Brightness, Lock Keys, Mic, Network, Media Up-Next).

pub mod indicators;
pub mod power;

pub use indicators::{IndicatorBanner, IndicatorFlyoutController, IndicatorKind, RepeatMode};
pub use power::{
    PowerActivateOutcome, PowerFlyoutController, compute_surface_alpha, needs_confirmation,
    reorder_action, to_bridge_kind, toggle_action_hidden, visible_actions,
};

#[cfg(test)]
mod tests {
    use super::*;
    use parget_core::{AppFilterMode, IndicatorFlyoutConfig, PowerAction, PowerFlyoutConfig};
    use win_bridge::LockKeysState;

    #[test]
    fn power_flyout_respects_order_hidden_confirmation_and_preview() {
        let mut cfg = PowerFlyoutConfig {
            confirm_shutdown: true,
            preview_only: false,
            ..PowerFlyoutConfig::default()
        };
        let mut ctrl = PowerFlyoutController::default();
        ctrl.show(&cfg);
        assert_eq!(
            visible_actions(&cfg)[ctrl.selected_index],
            PowerAction::Sleep
        );

        ctrl.select_next(&cfg);
        assert_eq!(
            visible_actions(&cfg)[ctrl.selected_index],
            PowerAction::Hibernate
        );

        // Shutdown requires confirmation when preview_only = false.
        assert_eq!(
            ctrl.request_action(PowerAction::Shutdown, &cfg),
            PowerActivateOutcome::NeedsConfirmation(PowerAction::Shutdown)
        );
        ctrl.cancel_pending();
        assert!(ctrl.pending_confirmation.is_none());

        // Preview mode simulates cleanly without confirmation gate.
        cfg.preview_only = true;
        assert_eq!(
            ctrl.request_action(PowerAction::Shutdown, &cfg),
            PowerActivateOutcome::Previewed(PowerAction::Shutdown)
        );
        assert!(!ctrl.open);

        // Reorder and toggle visibility.
        reorder_action(&mut cfg, PowerAction::Lock, true);
        assert_eq!(cfg.action_order[1], PowerAction::Lock);
        toggle_action_hidden(&mut cfg, PowerAction::Hibernate);
        assert!(!visible_actions(&cfg).contains(&PowerAction::Hibernate));
    }

    #[test]
    fn surface_alpha_separates_blur_and_transparency() {
        let with_blur = compute_surface_alpha(0.5, true, false);
        let without_blur = compute_surface_alpha(0.5, false, false);
        let high_contrast = compute_surface_alpha(0.9, true, true);
        assert!((with_blur - 0.55).abs() < 0.01);
        assert!((without_blur - 0.825).abs() < 0.01);
        assert!((high_contrast - 1.0).abs() < 0.001);
    }

    #[test]
    fn indicator_flyout_filters_apps_detects_lock_keys_and_expires() {
        let cfg = IndicatorFlyoutConfig {
            auto_dismiss_secs: 1.5,
            hide_in_fullscreen: true,
            media_app_filter_mode: AppFilterMode::Blocklist,
            media_app_list: vec!["noisy.exe".to_string()],
            ..IndicatorFlyoutConfig::default()
        };
        let mut ctrl = IndicatorFlyoutController::default();

        assert!(!ctrl.trigger_media(&cfg, "noisy.exe", "Ad", "Bot", false));
        assert!(ctrl.trigger_media(&cfg, "spotify.exe", "Midnight", "Studio", false));
        assert!(!ctrl.trigger_volume(&cfg, 0.5, false, "Speakers", true));

        let toggled = ctrl.poll_lock_keys(
            &cfg,
            LockKeysState {
                caps_lock: true,
                ..LockKeysState::default()
            },
            false,
        );
        assert!(toggled);
        assert_eq!(
            ctrl.active.as_ref().map(|b| b.title.as_str()),
            Some("Caps Lock")
        );

        assert!(ctrl.tick(0.5));
        assert!(!ctrl.tick(2.0));
        assert!(ctrl.active.is_none());
        assert_eq!(RepeatMode::Off.cycle(), RepeatMode::All);
    }
}
