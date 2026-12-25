//! VSync frame pacer with automatic **0% GPU idle-sleep** detection.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::Duration;

/// Current rendering state reported by [`FramePacer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderState {
    /// Animations or reactive content require frame redraws.
    Active,
    /// All springs settled — host should sleep until the next OS/input event.
    IdleSleep,
}

/// Rolling frame-timing diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct FrameStats {
    /// Rolling average frame time in milliseconds.
    pub avg_frame_ms: f32,
    /// Approximate p99 frame time in milliseconds.
    pub p99_frame_ms: f32,
    /// Effective instantaneous FPS.
    pub fps: f32,
    /// Total dropped frames exceeding budget.
    pub dropped_frames: u64,
    /// True when currently sleeping at 0% GPU idle.
    pub idle_sleeping: bool,
}

/// Manages frame budget pacing (60Hz–240Hz) and idle-sleep state transitions.
#[derive(Debug, Clone)]
pub struct FramePacer {
    target_hz: u32,
    samples_ms: VecDeque<f32>,
    max_samples: usize,
    dropped_frames: u64,
    idle_frames: u32,
    sleep_after_idle_frames: u32,
    state: RenderState,
}

impl FramePacer {
    /// Creates a new frame pacer targeting `target_hz` (clamped 30–240Hz).
    #[must_use]
    pub fn new(target_hz: u32) -> Self {
        Self {
            target_hz: target_hz.clamp(30, 240),
            samples_ms: VecDeque::with_capacity(120),
            max_samples: 120,
            dropped_frames: 0,
            idle_frames: 0,
            sleep_after_idle_frames: 3,
            state: RenderState::IdleSleep,
        }
    }

    /// Updates target refresh rate.
    pub fn set_target_hz(&mut self, hz: u32) {
        self.target_hz = hz.clamp(30, 240);
    }

    /// Target frame budget duration.
    #[must_use]
    pub fn frame_budget(&self) -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(self.target_hz))
    }

    /// Current render state.
    #[must_use]
    pub const fn state(&self) -> RenderState {
        self.state
    }

    /// Wakes the pacer immediately when new input, notification, or animation starts.
    pub fn request_frame(&mut self) {
        self.idle_frames = 0;
        self.state = RenderState::Active;
    }

    /// Records a completed frame duration and whether any animation remains active.
    pub fn record_frame(
        &mut self,
        frame_duration: Duration,
        any_active_animation: bool,
    ) -> RenderState {
        let ms = frame_duration.as_secs_f32() * 1000.0;
        let budget_ms = self.frame_budget().as_secs_f32() * 1000.0;
        if ms > budget_ms * 1.25 {
            self.dropped_frames = self.dropped_frames.saturating_add(1);
        }
        if self.samples_ms.len() >= self.max_samples {
            self.samples_ms.pop_front();
        }
        self.samples_ms.push_back(ms);

        if any_active_animation {
            self.idle_frames = 0;
            self.state = RenderState::Active;
        } else {
            self.idle_frames = self.idle_frames.saturating_add(1);
            if self.idle_frames >= self.sleep_after_idle_frames {
                self.state = RenderState::IdleSleep;
            }
        }
        self.state
    }

    /// Returns rolling frame-time diagnostics.
    #[must_use]
    pub fn stats(&self) -> FrameStats {
        if self.samples_ms.is_empty() {
            return FrameStats {
                idle_sleeping: self.state == RenderState::IdleSleep,
                ..FrameStats::default()
            };
        }
        let sum: f32 = self.samples_ms.iter().sum();
        let avg = sum / self.samples_ms.len() as f32;
        let mut sorted: Vec<f32> = self.samples_ms.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let p99_idx = ((sorted.len() as f32 * 0.99).ceil() as usize).saturating_sub(1);
        let p99 = sorted[p99_idx.min(sorted.len() - 1)];
        let fps = if avg > 0.001 { 1000.0 / avg } else { 0.0 };
        FrameStats {
            avg_frame_ms: avg,
            p99_frame_ms: p99,
            fps,
            dropped_frames: self.dropped_frames,
            idle_sleeping: self.state == RenderState::IdleSleep,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enters_idle_sleep_after_settled_frames() {
        let mut pacer = FramePacer::new(120);
        pacer.request_frame();
        assert_eq!(pacer.state(), RenderState::Active);
        assert_eq!(
            pacer.record_frame(Duration::from_millis(4), false),
            RenderState::Active
        );
        assert_eq!(
            pacer.record_frame(Duration::from_millis(4), false),
            RenderState::Active
        );
        assert_eq!(
            pacer.record_frame(Duration::from_millis(4), false),
            RenderState::IdleSleep
        );
        assert!(pacer.stats().idle_sleeping);
    }
}
