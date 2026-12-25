#![forbid(unsafe_code)]
//! Damped spring physics, easing curves, and VSync frame pacing with automatic **0% GPU idle-sleep**.

pub mod easing;
pub mod pacer;
pub mod spring;

pub use easing::{
    cubic_bezier, ease_in_cubic, ease_in_out_cubic, ease_out_cubic, ease_out_expo, ease_out_quint,
    linear,
};
pub use pacer::{FramePacer, FrameStats, RenderState};
pub use spring::{Spring, Spring2D, SpringConfig};
