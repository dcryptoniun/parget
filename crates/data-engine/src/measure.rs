//! Unified Rainmeter-style Measure registry binding live data sources to Widgets.

use crate::audio_fft::SpectrumFrame;
use crate::expr::{eval_expression, format_bytes, format_uptime};
use crate::media::NowPlayingSnapshot;
use crate::sensors::SensorSnapshot;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Built-in Measure data source types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MeasureKind {
    /// Total CPU load percentage.
    Cpu,
    /// RAM usage percentage.
    Memory,
    /// Network download rate.
    NetDown,
    /// Network upload rate.
    NetUp,
    /// System uptime string.
    Uptime,
    /// Battery charge percentage.
    Battery,
    /// Audio FFT bass energy (0–100%).
    AudioBass,
    /// Audio FFT peak energy (0–100%).
    AudioPeak,
    /// Local formatted clock time.
    Clock {
        /// `chrono` format string (e.g., `%H:%M`).
        format: String,
    },
    /// NowPlaying track title.
    MediaTitle,
    /// Custom math/logic formula referencing live variables (`cpu`, `mem`, `bass`, `peak`, `uptime`).
    Formula {
        /// Expression string.
        expression: String,
    },
    /// Recycle Bin total size (`SHQueryRecycleBinW`).
    RecycleBinBytes,
    /// Recycle Bin item count (`SHQueryRecycleBinW`).
    RecycleBinCount,
    /// Percentage of free disk space across mounted volumes.
    DiskFreePercent,
    /// Maximum reported CPU/system temperature in Celsius.
    CpuTemp,
    /// Latest polled weather condition & temperature.
    Weather,
}

/// Resolved value emitted by a Measure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeasureValue {
    /// Numeric value (0–100 for percentages, raw otherwise).
    pub numeric: f64,
    /// Display-ready formatted text.
    pub formatted: String,
}

/// Holds current snapshots from all data sources and evaluates Measures on demand.
#[derive(Debug, Default)]
pub struct MeasureRegistry {
    /// Latest sensor snapshot.
    pub sensors: SensorSnapshot,
    /// Latest audio spectrum frame.
    pub spectrum: Option<SpectrumFrame>,
    /// Latest NowPlaying snapshot.
    pub media: NowPlayingSnapshot,
    /// Latest Recycle Bin snapshot.
    pub recycle_bin: win_bridge::RecycleBinInfo,
    /// Latest weather snapshot if polled.
    pub weather: Option<crate::web_measures::WeatherSnapshot>,
}

impl MeasureRegistry {
    /// Builds the variable table used by custom formula expressions.
    #[must_use]
    pub fn formula_vars(&self) -> HashMap<String, f64> {
        let mut vars = HashMap::new();
        vars.insert("cpu".to_string(), f64::from(self.sensors.cpu_total_percent));
        vars.insert("mem".to_string(), f64::from(self.sensors.memory_percent));
        vars.insert("uptime".to_string(), self.sensors.uptime_secs as f64);
        vars.insert(
            "battery".to_string(),
            f64::from(self.sensors.battery_percent.unwrap_or(100)),
        );
        vars.insert(
            "bass".to_string(),
            f64::from(self.spectrum.as_ref().map_or(0.0, |s| s.bass * 100.0)),
        );
        vars.insert(
            "peak".to_string(),
            f64::from(self.spectrum.as_ref().map_or(0.0, |s| s.peak * 100.0)),
        );
        vars.insert(
            "recycle_bytes".to_string(),
            self.recycle_bin.size_bytes as f64,
        );
        vars.insert(
            "recycle_items".to_string(),
            self.recycle_bin.item_count as f64,
        );
        if let Some(ref w) = self.weather {
            vars.insert("temp_c".to_string(), w.temp_c);
        }
        vars
    }

    /// Evaluates a single [`MeasureKind`].
    #[must_use]
    pub fn evaluate(&self, kind: &MeasureKind) -> MeasureValue {
        match kind {
            MeasureKind::Cpu => MeasureValue {
                numeric: f64::from(self.sensors.cpu_total_percent),
                formatted: format!("{:.0}%", self.sensors.cpu_total_percent),
            },
            MeasureKind::Memory => MeasureValue {
                numeric: f64::from(self.sensors.memory_percent),
                formatted: format!(
                    "{:.0}% ({})",
                    self.sensors.memory_percent,
                    format_bytes(self.sensors.memory_used_bytes)
                ),
            },
            MeasureKind::NetDown => MeasureValue {
                numeric: self.sensors.net_rx_bytes_per_sec as f64,
                formatted: format!("{}/s", format_bytes(self.sensors.net_rx_bytes_per_sec)),
            },
            MeasureKind::NetUp => MeasureValue {
                numeric: self.sensors.net_tx_bytes_per_sec as f64,
                formatted: format!("{}/s", format_bytes(self.sensors.net_tx_bytes_per_sec)),
            },
            MeasureKind::Uptime => MeasureValue {
                numeric: self.sensors.uptime_secs as f64,
                formatted: format_uptime(self.sensors.uptime_secs),
            },
            MeasureKind::Battery => {
                let pct = f64::from(self.sensors.battery_percent.unwrap_or(100));
                MeasureValue {
                    numeric: pct,
                    formatted: format!("{pct:.0}%"),
                }
            }
            MeasureKind::AudioBass => {
                let v = f64::from(self.spectrum.as_ref().map_or(0.0, |s| s.bass * 100.0));
                MeasureValue {
                    numeric: v,
                    formatted: format!("{v:.0}%"),
                }
            }
            MeasureKind::AudioPeak => {
                let v = f64::from(self.spectrum.as_ref().map_or(0.0, |s| s.peak * 100.0));
                MeasureValue {
                    numeric: v,
                    formatted: format!("{v:.0}%"),
                }
            }
            MeasureKind::Clock { format } => MeasureValue {
                numeric: 0.0,
                formatted: Local::now().format(format).to_string(),
            },
            MeasureKind::MediaTitle => MeasureValue {
                numeric: f64::from(self.media.progress() * 100.0),
                formatted: format!("{} — {}", self.media.title, self.media.artist),
            },
            MeasureKind::Formula { expression } => {
                let vars = self.formula_vars();
                match eval_expression(expression, &vars) {
                    Ok(v) => MeasureValue {
                        numeric: v,
                        formatted: format!("{v:.1}"),
                    },
                    Err(e) => MeasureValue {
                        numeric: 0.0,
                        formatted: format!("ERR: {e}"),
                    },
                }
            }
            MeasureKind::RecycleBinBytes => MeasureValue {
                numeric: self.recycle_bin.size_bytes as f64,
                formatted: format_bytes(self.recycle_bin.size_bytes),
            },
            MeasureKind::RecycleBinCount => MeasureValue {
                numeric: self.recycle_bin.item_count as f64,
                formatted: format!("{} items", self.recycle_bin.item_count),
            },
            MeasureKind::DiskFreePercent => {
                let pct = if self.sensors.disk_total_bytes > 0 {
                    (self.sensors.disk_available_bytes as f64
                        / self.sensors.disk_total_bytes as f64)
                        * 100.0
                } else {
                    0.0
                };
                MeasureValue {
                    numeric: pct,
                    formatted: format!("{pct:.0}% free"),
                }
            }
            MeasureKind::CpuTemp => {
                let t = self.sensors.max_temp_celsius.unwrap_or(0.0);
                MeasureValue {
                    numeric: f64::from(t),
                    formatted: if self.sensors.max_temp_celsius.is_some() {
                        format!("{t:.0}°C")
                    } else {
                        "N/A".to_string()
                    },
                }
            }
            MeasureKind::Weather => match &self.weather {
                Some(w) => MeasureValue {
                    numeric: w.temp_c,
                    formatted: format!("{:.0}°C · {}", w.temp_c, w.condition),
                },
                None => MeasureValue {
                    numeric: 0.0,
                    formatted: "—".to_string(),
                },
            },
        }
    }
}
