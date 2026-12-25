//! Numerically stable damped spring physics (`stiffness`, `damping`, `mass`).

use serde::{Deserialize, Serialize};

/// Parameters defining a physical damped harmonic oscillator.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringConfig {
    /// Spring tension / stiffness coefficient.
    pub stiffness: f32,
    /// Viscous damping coefficient.
    pub damping: f32,
    /// Simulated mass.
    pub mass: f32,
    /// Position tolerance for considering the spring settled.
    pub rest_epsilon: f32,
    /// Velocity tolerance for considering the spring settled.
    pub rest_velocity: f32,
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self::snappy()
    }
}

impl SpringConfig {
    /// Crisp, responsive UI motion preset.
    #[must_use]
    pub const fn snappy() -> Self {
        Self {
            stiffness: 380.0,
            damping: 30.0,
            mass: 1.0,
            rest_epsilon: 0.001,
            rest_velocity: 0.005,
        }
    }

    /// Soft, gentle transition preset.
    #[must_use]
    pub const fn gentle() -> Self {
        Self {
            stiffness: 180.0,
            damping: 22.0,
            mass: 1.0,
            rest_epsilon: 0.001,
            rest_velocity: 0.005,
        }
    }

    /// Expressive slight-overshoot preset for Live Island morphs.
    #[must_use]
    pub const fn island_morph() -> Self {
        Self {
            stiffness: 320.0,
            damping: 24.0,
            mass: 0.9,
            rest_epsilon: 0.002,
            rest_velocity: 0.01,
        }
    }

    /// Fast dock icon magnification spring.
    #[must_use]
    pub const fn dock_magnify() -> Self {
        Self {
            stiffness: 460.0,
            damping: 34.0,
            mass: 0.85,
            rest_epsilon: 0.002,
            rest_velocity: 0.01,
        }
    }

    /// Computes critical damping ratio (`< 1` underdamped, `1` critical, `> 1` overdamped).
    #[must_use]
    pub fn damping_ratio(&self) -> f32 {
        let denom = 2.0 * (self.stiffness.max(1e-6) * self.mass.max(1e-6)).sqrt();
        self.damping / denom
    }
}

/// One-dimensional damped spring oscillator.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spring {
    /// Current animated value.
    pub value: f32,
    /// Target value.
    pub target: f32,
    /// Current velocity.
    pub velocity: f32,
    /// Oscillator configuration.
    pub config: SpringConfig,
}

impl Spring {
    /// Creates a settled spring at `initial`.
    #[must_use]
    pub const fn new(initial: f32, config: SpringConfig) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            config,
        }
    }

    /// Updates target without resetting velocity.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Immediately jumps to `value` with zero velocity (used for Reduce Motion).
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    /// Returns `true` when position and velocity are within rest tolerances.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        (self.target - self.value).abs() <= self.config.rest_epsilon
            && self.velocity.abs() <= self.config.rest_velocity
    }

    /// Advances the spring by `dt_secs` using substepped semi-implicit Euler integration.
    /// Returns `true` if the spring is still animating.
    pub fn tick(&mut self, dt_secs: f32, reduce_motion: bool) -> bool {
        if reduce_motion {
            self.snap(self.target);
            return false;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        // Clamp huge pauses (e.g. debugger/sleep) to avoid blowing up.
        let dt = dt_secs.clamp(0.0, 0.1);
        let max_step = 1.0 / 240.0;
        let steps = ((dt / max_step).ceil() as usize).max(1);
        let h = dt / steps as f32;
        let inv_mass = 1.0 / self.config.mass.max(0.001);

        for _ in 0..steps {
            let displacement = self.value - self.target;
            let force = -self.config.stiffness * displacement - self.config.damping * self.velocity;
            let accel = force * inv_mass;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Two-dimensional damped spring for widget positions, Island dimensions, and parallax.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spring2D {
    /// Horizontal component.
    pub x: Spring,
    /// Vertical component.
    pub y: Spring,
}

impl Spring2D {
    /// Creates a settled 2D spring.
    #[must_use]
    pub const fn new(x: f32, y: f32, config: SpringConfig) -> Self {
        Self {
            x: Spring::new(x, config),
            y: Spring::new(y, config),
        }
    }

    /// Sets the 2D target.
    pub fn set_target(&mut self, x: f32, y: f32) {
        self.x.set_target(x);
        self.y.set_target(y);
    }

    /// Snaps both axes immediately.
    pub fn snap(&mut self, x: f32, y: f32) {
        self.x.snap(x);
        self.y.snap(y);
    }

    /// Advances both axes and returns `true` if either is still active.
    pub fn tick(&mut self, dt_secs: f32, reduce_motion: bool) -> bool {
        let ax = self.x.tick(dt_secs, reduce_motion);
        let ay = self.y.tick(dt_secs, reduce_motion);
        ax || ay
    }

    /// Returns `true` when both axes have settled.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.x.is_settled() && self.y.is_settled()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_and_sleeps() {
        let mut s = Spring::new(0.0, SpringConfig::snappy());
        s.set_target(100.0);
        let mut active = true;
        for _ in 0..240 {
            active = s.tick(1.0 / 120.0, false);
            if !active {
                break;
            }
        }
        assert!(!active);
        assert_eq!(s.value, 100.0);
        assert!(s.is_settled());
    }

    #[test]
    fn reduce_motion_snaps_instantly() {
        let mut s = Spring::new(0.0, SpringConfig::island_morph());
        s.set_target(250.0);
        assert!(!s.tick(0.016, true));
        assert_eq!(s.value, 250.0);
    }
}
