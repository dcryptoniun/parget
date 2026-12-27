#![forbid(unsafe_code)]
//! Rainmeter-style **Measures** engine for Parget.
//!
//! Provides hardware sensor telemetry (`sysinfo`), real-time FFT spectrum analysis
//! (`rustfft`), media NowPlaying snapshots with dominant color extraction, a safe
//! pure-Rust math/logic expression evaluator, and GlazeWM/Komorebi workspace parsers.

pub mod audio_fft;
pub mod expr;
pub mod measure;
pub mod media;
pub mod sensors;
pub mod twm;
pub mod web_measures;

pub use audio_fft::{AudioSpectrumAnalyzer, SpectrumFrame, generate_demo_samples};
pub use expr::{ExprError, eval_expression, format_bytes, format_uptime};
pub use measure::{MeasureKind, MeasureRegistry, MeasureValue};
pub use media::{NowPlayingSnapshot, extract_dominant_color_hex};
pub use sensors::{ProcessSnapshot, SensorCollector, SensorSnapshot};
pub use twm::{TwmProvider, WorkspaceInfo, parse_glazewm_workspaces, parse_komorebi_workspaces};
pub use web_measures::{
    FeedItem, WeatherSnapshot, WebMeasureError, extract_json_field, http_get_scoped,
    parse_feed_items, parse_open_meteo_json, wmo_condition,
};
