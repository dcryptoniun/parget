#![forbid(unsafe_code)]
//! Rainmeter-replacement Desktop Widget Engine, Meters, Widget Studio model,
//! Rainmeter `.ini` importer, and `.pgskin` export/import.

pub mod rainmeter_import;
pub mod studio;

pub use rainmeter_import::{
    RainmeterImportReport, import_rainmeter_ini, import_rainmeter_rmskin, parse_rainmeter_color,
};
pub use studio::{WidgetPreset, WidgetStudio};

use data_engine::MeasureKind;
use parget_core::{
    Capability, PackageKind, PackageManifest, PargetError, Result, SurfaceMaterial, build_package,
    extract_package,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Visual Meter primitive rendered on the desktop canvas via GPU.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "meter", rename_all = "snake_case")]
pub enum MeterKind {
    /// Text readout bound to a Measure.
    Text {
        /// Label prefix.
        prefix: String,
        /// Data source measure.
        measure: MeasureKind,
        /// Font size in logical pixels.
        font_size: f32,
    },
    /// Decorative rounded shape card.
    Shape {
        /// Corner radius.
        radius: f32,
        /// Fill hex color.
        fill_hex: String,
    },
    /// Circular arc/ring gauge (`0..=100`).
    ArcGauge {
        /// Gauge label.
        label: String,
        /// Data source measure.
        measure: MeasureKind,
        /// Accent hex color.
        accent_hex: String,
    },
    /// Horizontal bar graph (`0..=100`).
    BarGraph {
        /// Label.
        label: String,
        /// Data source measure.
        measure: MeasureKind,
        /// Accent hex color.
        accent_hex: String,
    },
    /// Rolling line/area histogram.
    Histogram {
        /// Series label (`cpu` or `mem`).
        series: String,
        /// Accent hex color.
        accent_hex: String,
    },
    /// Audio FFT equalizer bars.
    AudioBars {
        /// Number of bars to render.
        band_count: usize,
        /// Primary bar hex color.
        accent_hex: String,
    },
    /// Image/Icon placeholder.
    Image {
        /// Relative asset path.
        asset: String,
    },
    /// Interactive button emitting an action name.
    Button {
        /// Label.
        label: String,
        /// Action command.
        action: String,
    },
    /// Interactive slider control.
    Slider {
        /// Label.
        label: String,
        /// Range `(min, max)`.
        min: f32,
        /// Range max.
        max: f32,
        /// Current value.
        value: f32,
    },
}

/// Positioned desktop widget instance inside a skin layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetInstance {
    /// Unique instance ID.
    pub id: String,
    /// Display title.
    pub title: String,
    /// X position in logical pixels.
    pub x: f32,
    /// Y position in logical pixels.
    pub y: f32,
    /// Width in logical pixels.
    pub width: f32,
    /// Height in logical pixels.
    pub height: f32,
    /// Per-widget backdrop material.
    pub material: SurfaceMaterial,
    /// Opacity (`0.1..=1.0`).
    pub opacity: f32,
    /// Click-through / lock-in-place mode.
    pub locked: bool,
    /// Visible toggle.
    pub visible: bool,
    /// Meters rendered inside this widget card.
    pub meters: Vec<MeterKind>,
}

/// Serializable `.pgskin` layout document (`skin.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkinLayout {
    /// Skin display name.
    pub name: String,
    /// Skin author.
    pub author: String,
    /// Widgets defined in this skin.
    pub widgets: Vec<WidgetInstance>,
}

impl Default for SkinLayout {
    fn default() -> Self {
        Self::core_system_pulse()
    }
}

impl SkinLayout {
    /// Default built-in `System Pulse` skin demonstrating gauges, histograms, clock, and audio FFT.
    #[must_use]
    pub fn core_system_pulse() -> Self {
        Self {
            name: "System Pulse".to_string(),
            author: "Mayank Meena".to_string(),
            widgets: vec![
                WidgetInstance {
                    id: "clock-card".to_string(),
                    title: "Desktop Clock".to_string(),
                    x: 32.0,
                    y: 48.0,
                    width: 240.0,
                    height: 112.0,
                    material: SurfaceMaterial::Acrylic,
                    opacity: 0.96,
                    locked: false,
                    visible: true,
                    meters: vec![
                        MeterKind::Text {
                            prefix: String::new(),
                            measure: MeasureKind::Clock {
                                format: "%H:%M".to_string(),
                            },
                            font_size: 40.0,
                        },
                        MeterKind::Text {
                            prefix: "UPTIME ".to_string(),
                            measure: MeasureKind::Uptime,
                            font_size: 12.0,
                        },
                    ],
                },
                WidgetInstance {
                    id: "vitals-card".to_string(),
                    title: "System Vitals".to_string(),
                    x: 32.0,
                    y: 176.0,
                    width: 240.0,
                    height: 184.0,
                    material: SurfaceMaterial::Mica,
                    opacity: 0.94,
                    locked: false,
                    visible: true,
                    meters: vec![
                        MeterKind::ArcGauge {
                            label: "CPU".to_string(),
                            measure: MeasureKind::Cpu,
                            accent_hex: "#38BDF8".to_string(),
                        },
                        MeterKind::BarGraph {
                            label: "RAM".to_string(),
                            measure: MeasureKind::Memory,
                            accent_hex: "#818CF8".to_string(),
                        },
                        MeterKind::Histogram {
                            series: "cpu".to_string(),
                            accent_hex: "#38BDF8".to_string(),
                        },
                    ],
                },
                WidgetInstance {
                    id: "fft-card".to_string(),
                    title: "Audio Spectrum".to_string(),
                    x: 288.0,
                    y: 48.0,
                    width: 264.0,
                    height: 128.0,
                    material: SurfaceMaterial::Acrylic,
                    opacity: 0.92,
                    locked: false,
                    visible: true,
                    meters: vec![MeterKind::AudioBars {
                        band_count: 24,
                        accent_hex: "#38BDF8".to_string(),
                    }],
                },
            ],
        }
    }
}

/// Alignment guide detected while dragging a widget in Widget Studio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlignmentGuide {
    /// True for vertical line (`x`), false for horizontal line (`y`).
    pub vertical: bool,
    /// Coordinate position in logical pixels.
    pub position: f32,
}

/// Snaps `(x, y)` to a magnetic grid if enabled.
#[must_use]
pub fn snap_to_grid(x: f32, y: f32, grid_size: f32, enabled: bool) -> (f32, f32) {
    if !enabled || grid_size <= 1.0 {
        return (x, y);
    }
    (
        (x / grid_size).round() * grid_size,
        (y / grid_size).round() * grid_size,
    )
}

/// Computes alignment guides when dragging `moving_id` near sibling edges.
#[must_use]
pub fn detect_alignment_guides(
    widgets: &[WidgetInstance],
    moving_id: &str,
    tolerance: f32,
) -> Vec<AlignmentGuide> {
    let Some(active) = widgets.iter().find(|w| w.id == moving_id) else {
        return Vec::new();
    };
    let mut guides = Vec::new();
    for other in widgets {
        if other.id == moving_id || !other.visible {
            continue;
        }
        if (active.x - other.x).abs() <= tolerance {
            guides.push(AlignmentGuide {
                vertical: true,
                position: other.x,
            });
        }
        if (active.y - other.y).abs() <= tolerance {
            guides.push(AlignmentGuide {
                vertical: false,
                position: other.y,
            });
        }
    }
    guides
}

/// Exports a [`SkinLayout`] into a `.pgskin` archive package.
pub fn export_pgskin(path: &Path, id: &str, version: &str, layout: &SkinLayout) -> Result<()> {
    let skin_toml = toml::to_string_pretty(layout)?;
    let manifest = PackageManifest {
        kind: PackageKind::Skin,
        id: id.to_string(),
        name: layout.name.clone(),
        version: version.to_string(),
        author: layout.author.clone(),
        description: format!("{} desktop widget pack", layout.name),
        license: "MIT".to_string(),
        entry: "skin.toml".to_string(),
        preview: None,
        min_parget_version: Some("0.1.0".to_string()),
        capabilities: vec![Capability::ReadSensors, Capability::AudioFft],
        settings: vec![],
        tags: vec!["widgets".to_string(), "skin".to_string()],
    };
    let mut files = BTreeMap::new();
    files.insert("skin.toml".to_string(), skin_toml.into_bytes());
    build_package(path, &manifest, &files)
}

/// Imports a [`SkinLayout`] from a `.pgskin` archive package.
pub fn import_pgskin(path: &Path, extract_dir: &Path) -> Result<SkinLayout> {
    let info = extract_package(path, extract_dir)?;
    if info.manifest.kind != PackageKind::Skin {
        return Err(PargetError::InvalidPackage(
            "archive is not a .pgskin widget pack".to_string(),
        ));
    }
    let skin_path = extract_dir.join(&info.manifest.entry);
    let raw = fs::read_to_string(skin_path)?;
    Ok(toml::from_str(&raw)?)
}

/// Returns `Win+D` survival placement flags from `win-bridge`.
#[must_use]
pub const fn widget_survival_flags() -> win_bridge::types::ShowDesktopFlags {
    win_bridge::show_desktop_survival_flags()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snap_and_pgskin_round_trip() {
        assert_eq!(snap_to_grid(23.0, 41.0, 16.0, true), (16.0, 48.0));
        let layout = SkinLayout::core_system_pulse();
        let guides = detect_alignment_guides(&layout.widgets, "vitals-card", 4.0);
        assert!(
            guides
                .iter()
                .any(|g| g.vertical && (g.position - 32.0).abs() < 0.01)
        );

        let dir = tempfile::tempdir().expect("tempdir");
        let pkg = dir.path().join("pulse.pgskin");
        export_pgskin(&pkg, "core.system-pulse", "1.0.0", &layout).expect("export");
        let imported = import_pgskin(&pkg, &dir.path().join("unpacked")).expect("import");
        assert_eq!(imported, layout);
    }
}
