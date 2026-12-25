//! Standard easing curves for shaders, transitions, and slide decks.

/// Linear interpolation.
#[must_use]
pub fn linear(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Cubic ease-in.
#[must_use]
pub fn ease_in_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x
}

/// Cubic ease-out.
#[must_use]
pub fn ease_out_cubic(t: f32) -> f32 {
    let x = 1.0 - t.clamp(0.0, 1.0);
    1.0 - x * x * x
}

/// Cubic ease-in-out.
#[must_use]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// Quintic ease-out.
#[must_use]
pub fn ease_out_quint(t: f32) -> f32 {
    let x = 1.0 - t.clamp(0.0, 1.0);
    1.0 - x.powi(5)
}

/// Exponential ease-out.
#[must_use]
pub fn ease_out_expo(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x >= 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * x)
    }
}

/// Evaluates a 1D cubic Bezier curve defined by control points `(x1, y1, x2, y2)`.
#[must_use]
pub fn cubic_bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let target = t.clamp(0.0, 1.0);
    let mut u = target;
    for _ in 0..8 {
        let x = bezier_sample(u, x1, x2) - target;
        let dx = bezier_derivative(u, x1, x2);
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - x / dx).clamp(0.0, 1.0);
    }
    bezier_sample(u, y1, y2)
}

fn bezier_sample(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn bezier_derivative(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}
