#![forbid(unsafe_code)]
//! Live Island (Dynamic Notch) state machine and integrated productivity modules.

use anim_engine::{Spring, Spring2D, SpringConfig};
use parget_core::{IslandConfig, IslandMode};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Visual state of the Live Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IslandState {
    /// Hidden (OLED burn-in protection until hover/event).
    Hidden,
    /// Compact resting pill.
    CompactPill,
    /// Expanded interactive card.
    ExpandedCard,
    /// Ultra-thin status line shown above maximized windows.
    ThinLine,
}

/// Active tab displayed inside the Expanded Card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IslandModule {
    /// Media controller & audio visualizer.
    Media,
    /// WinRT notifications feed.
    Notifications,
    /// Volume / Brightness / Mic / Bluetooth HUD.
    Hud,
    /// Clipboard history list.
    Clipboard,
    /// Drag-and-drop File Shelf.
    FileShelf,
    /// Pomodoro timer.
    Pomodoro,
    /// Quick scratchpad notes.
    Notes,
}

/// Transient system HUD indicator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudOverlay {
    /// HUD label (e.g., `Volume`, `Brightness`, `Microphone`, `Bluetooth`).
    pub label: String,
    /// Normalized value `0.0..=1.0`.
    pub value: f32,
    /// Optional muted/disabled state.
    pub muted: bool,
    /// Remaining display seconds.
    pub ttl_secs: f32,
}

/// Notification card queued inside the Island.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IslandNotification {
    /// Source app name.
    pub app: String,
    /// Title.
    pub title: String,
    /// Body text.
    pub body: String,
    /// Timestamp text.
    pub time_label: String,
}

/// Pomodoro timer state machine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PomodoroTimer {
    /// Focus duration in seconds.
    pub focus_secs: u32,
    /// Break duration in seconds.
    pub break_secs: u32,
    /// Remaining seconds in current phase.
    pub remaining_secs: f32,
    /// True during focus phase, false during break.
    pub is_focus_phase: bool,
    /// True while ticking down.
    pub running: bool,
    /// Completed focus rounds.
    pub completed_rounds: u32,
}

impl Default for PomodoroTimer {
    fn default() -> Self {
        Self {
            focus_secs: 25 * 60,
            break_secs: 5 * 60,
            remaining_secs: (25 * 60) as f32,
            is_focus_phase: true,
            running: false,
            completed_rounds: 0,
        }
    }
}

impl PomodoroTimer {
    /// Advances the timer and rolls between focus and break phases.
    pub fn tick(&mut self, dt_secs: f32) {
        if !self.running {
            return;
        }
        self.remaining_secs -= dt_secs.max(0.0);
        if self.remaining_secs <= 0.0 {
            if self.is_focus_phase {
                self.completed_rounds = self.completed_rounds.saturating_add(1);
                self.is_focus_phase = false;
                self.remaining_secs = self.break_secs as f32;
            } else {
                self.is_focus_phase = true;
                self.remaining_secs = self.focus_secs as f32;
            }
        }
    }

    /// Formats remaining time as `MM:SS`.
    #[must_use]
    pub fn formatted_remaining(&self) -> String {
        let total = self.remaining_secs.max(0.0).ceil() as u32;
        format!("{:02}:{:02}", total / 60, total % 60)
    }

    /// Resets back to full focus session.
    pub fn reset(&mut self) {
        self.running = false;
        self.is_focus_phase = true;
        self.remaining_secs = self.focus_secs as f32;
    }
}

/// Complete Live Island controller with spring-animated geometry.
#[derive(Debug, Clone)]
pub struct IslandController {
    /// Current logical state.
    pub state: IslandState,
    /// Active expanded module.
    pub active_module: IslandModule,
    /// Animated width/height in logical pixels.
    pub size: Spring2D,
    /// Animated corner radius.
    pub radius: Spring,
    /// Animated opacity (`0.0..=1.0`).
    pub opacity: Spring,
    /// Seconds since last user interaction.
    pub idle_secs: f32,
    /// Active transient HUD popup.
    pub hud: Option<HudOverlay>,
    /// Notification queue.
    pub notifications: VecDeque<IslandNotification>,
    /// Clipboard history (newest first).
    pub clipboard_history: VecDeque<String>,
    /// Staged File Shelf paths.
    pub file_shelf: Vec<String>,
    /// Pomodoro timer.
    pub pomodoro: PomodoroTimer,
    /// Quick scratchpad note text.
    pub quick_note: String,
    /// Multi-note scratchpad entries.
    pub notes: Vec<String>,
    /// Pinned clipboard entries that survive `clear_clipboard`.
    pub pinned_clipboard: Vec<String>,
    /// True when hovered by pointer.
    pub hovered: bool,
}

impl Default for IslandController {
    fn default() -> Self {
        let cfg = SpringConfig::island_morph();
        let (w, h, r, o) = target_geometry(IslandState::CompactPill);
        Self {
            state: IslandState::CompactPill,
            active_module: IslandModule::Media,
            size: Spring2D::new(w, h, cfg),
            radius: Spring::new(r, cfg),
            opacity: Spring::new(o, cfg),
            idle_secs: 0.0,
            hud: None,
            notifications: VecDeque::with_capacity(20),
            clipboard_history: VecDeque::with_capacity(25),
            file_shelf: Vec::new(),
            pomodoro: PomodoroTimer::default(),
            quick_note: String::new(),
            notes: vec!["Check release checksums".to_string()],
            pinned_clipboard: Vec::new(),
            hovered: false,
        }
    }
}

impl IslandController {
    /// Transitions to a new [`IslandState`] and retargets springs smoothly.
    pub fn set_state(&mut self, next: IslandState) {
        self.state = next;
        self.idle_secs = 0.0;
        let (w, h, r, o) = target_geometry(next);
        self.size.set_target(w, h);
        self.radius.set_target(r);
        self.opacity.set_target(o);
    }

    /// Shows a transient system HUD overlay (Volume, Brightness, Mic, Bluetooth).
    pub fn show_hud(&mut self, label: impl Into<String>, value: f32, muted: bool) {
        self.hud = Some(HudOverlay {
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            muted,
            ttl_secs: 2.2,
        });
        self.active_module = IslandModule::Hud;
        self.set_state(IslandState::ExpandedCard);
    }

    /// Pushes a notification card (capped at 20).
    pub fn push_notification(&mut self, notif: IslandNotification) {
        if self.notifications.len() >= 20 {
            self.notifications.pop_back();
        }
        self.notifications.push_front(notif);
        self.active_module = IslandModule::Notifications;
        self.set_state(IslandState::CompactPill);
    }

    /// Adds a clipboard text entry (deduplicated, newest first, max 25).
    pub fn record_clipboard(&mut self, entry: impl Into<String>) {
        let text = entry.into();
        if text.trim().is_empty() {
            return;
        }
        self.clipboard_history.retain(|x| x != &text);
        if self.clipboard_history.len() >= 25 {
            self.clipboard_history.pop_back();
        }
        self.clipboard_history.push_front(text);
    }

    /// Toggles pin status on a clipboard entry so it survives history clears.
    pub fn toggle_pin_clipboard(&mut self, entry: &str) {
        if let Some(pos) = self.pinned_clipboard.iter().position(|p| p == entry) {
            self.pinned_clipboard.remove(pos);
        } else {
            self.pinned_clipboard.push(entry.to_string());
        }
    }

    /// Searches pinned and recent clipboard entries (case-insensitive).
    #[must_use]
    pub fn search_clipboard(&self, query: &str) -> Vec<&str> {
        let q = query.trim().to_ascii_lowercase();
        let mut out: Vec<&str> = Vec::new();
        for p in &self.pinned_clipboard {
            if q.is_empty() || p.to_ascii_lowercase().contains(&q) {
                out.push(p.as_str());
            }
        }
        for c in &self.clipboard_history {
            if !self.pinned_clipboard.contains(c)
                && (q.is_empty() || c.to_ascii_lowercase().contains(&q))
            {
                out.push(c.as_str());
            }
        }
        out
    }

    /// Appends a new note to the Island multi-note list.
    pub fn add_note(&mut self, note: impl Into<String>) {
        let n = note.into().trim().to_string();
        if !n.is_empty() {
            self.notes.push(n);
        }
    }

    /// Removes a note by index.
    pub fn remove_note(&mut self, idx: usize) {
        if idx < self.notes.len() {
            self.notes.remove(idx);
        }
    }

    /// Drops a file path onto the Island File Shelf.
    pub fn add_to_shelf(&mut self, path: impl Into<String>) {
        let p = path.into();
        if !self.file_shelf.contains(&p) {
            self.file_shelf.push(p);
        }
    }

    /// Removes a file path from the Island File Shelf.
    pub fn remove_from_shelf(&mut self, path: &str) {
        self.file_shelf.retain(|p| p != path);
    }

    /// Clears all staged File Shelf paths.
    pub fn clear_shelf(&mut self) {
        self.file_shelf.clear();
    }

    /// Dismisses a notification by index.
    pub fn dismiss_notification(&mut self, idx: usize) {
        let _ = self.notifications.remove(idx);
    }

    /// Clears all queued notifications.
    pub fn clear_notifications(&mut self) {
        self.notifications.clear();
    }

    /// Clears unpinned clipboard history (pinned items are preserved).
    pub fn clear_clipboard(&mut self) {
        let pinned = &self.pinned_clipboard;
        self.clipboard_history.retain(|x| pinned.contains(x));
    }

    /// Advances springs, HUD expiry, OLED auto-hide, and Pomodoro timer.
    /// Returns `true` if redraws are still needed (false allows 0% GPU idle-sleep).
    pub fn tick(
        &mut self,
        dt_secs: f32,
        cfg: &IslandConfig,
        foreground_maximized: bool,
        reduce_motion: bool,
    ) -> bool {
        self.pomodoro.tick(dt_secs);

        if let Some(ref mut hud) = self.hud {
            hud.ttl_secs -= dt_secs;
            if hud.ttl_secs <= 0.0 {
                self.hud = None;
                if self.state == IslandState::ExpandedCard && !self.hovered {
                    self.set_state(resting_state(cfg, foreground_maximized));
                }
            }
        }

        if !self.hovered && self.hud.is_none() && self.state != IslandState::ExpandedCard {
            self.idle_secs += dt_secs;
            if cfg.oled_auto_hide && self.idle_secs >= cfg.auto_hide_seconds as f32 {
                if self.state != IslandState::Hidden {
                    self.set_state(IslandState::Hidden);
                }
            } else if foreground_maximized && cfg.thin_line_on_maximized {
                if self.state != IslandState::ThinLine {
                    self.set_state(IslandState::ThinLine);
                }
            } else if self.state == IslandState::ThinLine {
                self.set_state(resting_state(cfg, false));
            }
        }

        let s_active = self.size.tick(dt_secs, reduce_motion);
        let r_active = self.radius.tick(dt_secs, reduce_motion);
        let o_active = self.opacity.tick(dt_secs, reduce_motion);
        s_active || r_active || o_active || self.pomodoro.running || self.hud.is_some()
    }
}

fn resting_state(cfg: &IslandConfig, foreground_maximized: bool) -> IslandState {
    if foreground_maximized && cfg.thin_line_on_maximized {
        return IslandState::ThinLine;
    }
    match cfg.mode {
        IslandMode::Hidden => IslandState::Hidden,
        IslandMode::Compact => IslandState::CompactPill,
        IslandMode::ThinLine => IslandState::ThinLine,
    }
}

const fn target_geometry(state: IslandState) -> (f32, f32, f32, f32) {
    match state {
        IslandState::Hidden => (110.0, 4.0, 2.0, 0.08),
        IslandState::ThinLine => (180.0, 8.0, 4.0, 0.72),
        IslandState::CompactPill => (220.0, 38.0, 19.0, 1.0),
        IslandState::ExpandedCard => (390.0, 156.0, 26.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_morphs_and_auto_hides_for_oled() {
        let mut island = IslandController::default();
        let cfg = IslandConfig {
            oled_auto_hide: true,
            auto_hide_seconds: 2,
            ..IslandConfig::default()
        };
        island.show_hud("Volume", 0.75, false);
        assert_eq!(island.state, IslandState::ExpandedCard);
        for _ in 0..50 {
            island.tick(0.1, &cfg, false, false);
        }
        assert_eq!(island.state, IslandState::Hidden);
    }

    #[test]
    fn pomodoro_rolls_over_to_break() {
        let mut p = PomodoroTimer {
            focus_secs: 60,
            break_secs: 30,
            remaining_secs: 1.0,
            is_focus_phase: true,
            running: true,
            completed_rounds: 0,
        };
        p.tick(2.0);
        assert!(!p.is_focus_phase);
        assert_eq!(p.completed_rounds, 1);
    }

    #[test]
    fn island_notes_and_clipboard_pin_search() {
        let mut island = IslandController::default();
        island.record_clipboard("alpha token");
        island.record_clipboard("beta URL");
        island.toggle_pin_clipboard("alpha token");
        island.clear_clipboard();
        assert_eq!(island.search_clipboard(""), vec!["alpha token"]);
        assert!(island.search_clipboard("BETA").is_empty());

        let base = island.notes.len();
        island.add_note("Ship Parget v0.2.0");
        assert_eq!(island.notes.len(), base + 1);
        island.remove_note(base);
        assert_eq!(island.notes.len(), base);
    }
}
