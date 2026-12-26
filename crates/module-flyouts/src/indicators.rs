//! Transient system indicator flyouts (Volume, Brightness, Lock Keys, Mic, Media, Network)
//! with repeat/shuffle/Up-Next state and per-app allow/block filtering.

use parget_core::{AppFilterMode, IndicatorFlyoutConfig};
use serde::{Deserialize, Serialize};
use win_bridge::LockKeysState;

/// Repeat mode for media mini-card flyouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RepeatMode {
    /// Play through queue once.
    #[default]
    Off,
    /// Loop entire queue.
    All,
    /// Repeat active track.
    One,
}

impl RepeatMode {
    /// Cycles `Off -> All -> One -> Off`.
    #[must_use]
    pub const fn cycle(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    /// Short display badge.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Repeat Off",
            Self::All => "Repeat All",
            Self::One => "Repeat One",
        }
    }
}

/// Indicator category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndicatorKind {
    /// Output volume slider popup.
    Volume,
    /// Display brightness slider popup.
    Brightness,
    /// Microphone mute/level indicator.
    Microphone,
    /// Caps / Num / Scroll Lock state indicator.
    LockKey,
    /// Active media playback / Up Next card.
    Media,
    /// Wi-Fi / Bluetooth / Battery status toggle.
    Network,
}

/// Active transient indicator popup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndicatorBanner {
    /// Category.
    pub kind: IndicatorKind,
    /// Title (e.g., `Volume`, `Caps Lock`, `Up Next`).
    pub title: String,
    /// Optional detail text (device name, track artist, etc.).
    pub subtitle: String,
    /// Optional normalized meter value `0.0..=1.0`.
    pub value: Option<f32>,
    /// True when muted / locked / enabled badge should highlight.
    pub toggled: bool,
    /// Remaining display seconds before auto-dismiss.
    pub ttl_secs: f32,
}

/// Coordinator for transient system indicator flyouts.
#[derive(Debug, Clone, Default)]
pub struct IndicatorFlyoutController {
    /// Currently visible banner, if any.
    pub active: Option<IndicatorBanner>,
    /// Media repeat mode.
    pub repeat: RepeatMode,
    /// Media shuffle toggle.
    pub shuffle: bool,
    /// Last polled hardware lock-key state for change detection.
    pub last_lock_keys: LockKeysState,
    /// Simulated or queried next track title for "Up Next" banners.
    pub up_next_title: String,
}

impl IndicatorFlyoutController {
    /// Shows a banner if enabled in `cfg` and not suppressed by fullscreen rules.
    pub fn show(
        &mut self,
        cfg: &IndicatorFlyoutConfig,
        mut banner: IndicatorBanner,
        fullscreen_active: bool,
    ) -> bool {
        if !cfg.enabled || (fullscreen_active && cfg.hide_in_fullscreen) {
            return false;
        }
        let allowed = match banner.kind {
            IndicatorKind::Volume => cfg.enable_volume,
            IndicatorKind::Brightness => cfg.enable_brightness,
            IndicatorKind::Microphone => cfg.enable_mic,
            IndicatorKind::LockKey => cfg.enable_lock_keys,
            IndicatorKind::Media => cfg.enable_media,
            IndicatorKind::Network => cfg.enable_network,
        };
        if !allowed {
            return false;
        }
        banner.ttl_secs = cfg.auto_dismiss_secs.clamp(0.5, 10.0);
        self.active = Some(banner);
        true
    }

    /// Triggers a Volume indicator banner.
    pub fn trigger_volume(
        &mut self,
        cfg: &IndicatorFlyoutConfig,
        level: f32,
        muted: bool,
        device: &str,
        fullscreen_active: bool,
    ) -> bool {
        self.show(
            cfg,
            IndicatorBanner {
                kind: IndicatorKind::Volume,
                title: "Volume".to_string(),
                subtitle: if cfg.show_device_name {
                    device.to_string()
                } else {
                    String::new()
                },
                value: Some(level.clamp(0.0, 1.0)),
                toggled: muted,
                ttl_secs: cfg.auto_dismiss_secs,
            },
            fullscreen_active,
        )
    }

    /// Triggers a Brightness indicator banner.
    pub fn trigger_brightness(
        &mut self,
        cfg: &IndicatorFlyoutConfig,
        level: f32,
        display: &str,
        fullscreen_active: bool,
    ) -> bool {
        self.show(
            cfg,
            IndicatorBanner {
                kind: IndicatorKind::Brightness,
                title: "Brightness".to_string(),
                subtitle: if cfg.show_device_name {
                    display.to_string()
                } else {
                    String::new()
                },
                value: Some(level.clamp(0.0, 1.0)),
                toggled: false,
                ttl_secs: cfg.auto_dismiss_secs,
            },
            fullscreen_active,
        )
    }

    /// Checks hardware lock keys and emits a banner if any lock key toggled.
    pub fn poll_lock_keys(
        &mut self,
        cfg: &IndicatorFlyoutConfig,
        next: LockKeysState,
        fullscreen_active: bool,
    ) -> bool {
        let prev = self.last_lock_keys;
        self.last_lock_keys = next;
        let changed = if next.caps_lock != prev.caps_lock {
            Some(("Caps Lock", next.caps_lock))
        } else if next.num_lock != prev.num_lock {
            Some(("Num Lock", next.num_lock))
        } else if next.scroll_lock != prev.scroll_lock {
            Some(("Scroll Lock", next.scroll_lock))
        } else {
            None
        };
        if let Some((label, on)) = changed {
            return self.show(
                cfg,
                IndicatorBanner {
                    kind: IndicatorKind::LockKey,
                    title: label.to_string(),
                    subtitle: if on { "ON" } else { "OFF" }.to_string(),
                    value: None,
                    toggled: on,
                    ttl_secs: cfg.auto_dismiss_secs,
                },
                fullscreen_active,
            );
        }
        false
    }

    /// Returns true if `source_app` passes the user's allowlist/blocklist filter.
    #[must_use]
    pub fn is_media_app_allowed(cfg: &IndicatorFlyoutConfig, source_app: &str) -> bool {
        let needle = source_app.trim().to_ascii_lowercase();
        let listed = cfg
            .media_app_list
            .iter()
            .any(|a| a.trim().eq_ignore_ascii_case(&needle));
        match cfg.media_app_filter_mode {
            AppFilterMode::All => true,
            AppFilterMode::Allowlist => listed,
            AppFilterMode::Blocklist => !listed,
        }
    }

    /// Triggers an "Up Next" / active track media flyout if allowed by app filter rules.
    pub fn trigger_media(
        &mut self,
        cfg: &IndicatorFlyoutConfig,
        source_app: &str,
        title: &str,
        artist: &str,
        fullscreen_active: bool,
    ) -> bool {
        if !Self::is_media_app_allowed(cfg, source_app) {
            return false;
        }
        let heading = if cfg.show_up_next && !self.up_next_title.is_empty() {
            format!("Now Playing · Next: {}", self.up_next_title)
        } else {
            "Now Playing".to_string()
        };
        self.show(
            cfg,
            IndicatorBanner {
                kind: IndicatorKind::Media,
                title: title.to_string(),
                subtitle: format!("{artist} — {heading}"),
                value: None,
                toggled: self.shuffle,
                ttl_secs: cfg.auto_dismiss_secs,
            },
            fullscreen_active,
        )
    }

    /// Advances active banner TTL and dismisses when expired.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if let Some(ref mut banner) = self.active {
            banner.ttl_secs -= dt_secs.max(0.0);
            if banner.ttl_secs <= 0.0 {
                self.active = None;
                return false;
            }
            return true;
        }
        false
    }
}
