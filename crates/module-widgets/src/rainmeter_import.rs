//! Rainmeter `.ini` skin importer converting legacy INI skins directly into Parget [`SkinLayout`]s.
//!
//! Supports `[Measure*]` (`CPU`, `Memory`, `PhysicalMemory`, `NetIn`, `NetOut`, `Time`, `Uptime`,
//! `RecycleBin`, `Calc`/`Formula`) and `[Meter*]` (`String`, `Bar`, `Roundline`, `Histogram`,
//! `Image`, `Shape`), colors (`R,G,B[,A]` -> `#RRGGBB`), coordinates, and dynamic positioning.

use crate::{MeterKind, SkinLayout, WidgetInstance};
use data_engine::MeasureKind;
use parget_core::SurfaceMaterial;
use std::collections::BTreeMap;

/// Summary returned alongside the imported [`SkinLayout`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RainmeterImportReport {
    /// Number of `[Measure*]` sections parsed.
    pub measures_parsed: usize,
    /// Number of `[Meter*]` sections converted.
    pub meters_converted: usize,
    /// Non-fatal conversion notes (e.g., unsupported legacy plugins).
    pub warnings: Vec<String>,
}

/// Converts a Rainmeter `.ini` skin document into a native Parget [`SkinLayout`].
#[must_use]
pub fn import_rainmeter_ini(
    skin_name: &str,
    ini_source: &str,
) -> (SkinLayout, RainmeterImportReport) {
    let sections = parse_ini_sections(ini_source);
    let mut measures: BTreeMap<String, MeasureKind> = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut meters = Vec::new();
    let mut max_x = 220.0_f32;
    let mut max_y = 120.0_f32;
    let mut author = "Imported from Rainmeter".to_string();

    if let Some(meta) = sections.get("metadata")
        && let Some(a) = meta.get("author")
        && !a.is_empty()
    {
        author = a.clone();
    }

    // First pass: collect Measures.
    for (section, kv) in &sections {
        if let Some(raw_type) = kv.get("measure") {
            let mk = match raw_type.to_ascii_lowercase().as_str() {
                "cpu" => MeasureKind::Cpu,
                "physicalmemory" | "memory" => MeasureKind::Memory,
                "netin" => MeasureKind::NetDown,
                "netout" => MeasureKind::NetUp,
                "uptime" => MeasureKind::Uptime,
                "recyclemanager" | "recyclebin" => MeasureKind::RecycleBinBytes,
                "time" => MeasureKind::Clock {
                    format: kv
                        .get("format")
                        .cloned()
                        .unwrap_or_else(|| "%H:%M".to_string()),
                },
                "calc" => MeasureKind::Formula {
                    expression: kv
                        .get("formula")
                        .cloned()
                        .unwrap_or_else(|| "0".to_string()),
                },
                other => {
                    warnings.push(format!(
                        "Section [{section}]: unsupported Rainmeter measure '{other}', mapped to Formula(0)"
                    ));
                    MeasureKind::Formula {
                        expression: "0".to_string(),
                    }
                }
            };
            measures.insert(section.clone(), mk);
        }
    }

    // Second pass: convert Meters.
    for (section, kv) in &sections {
        let Some(meter_type) = kv.get("meter") else {
            continue;
        };
        let x = kv
            .get("x")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        let y = kv
            .get("y")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0);
        let w = kv
            .get("w")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(180.0);
        let h = kv
            .get("h")
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(28.0);
        max_x = max_x.max(x + w + 24.0);
        max_y = max_y.max(y + h + 44.0);

        let bound_measure = kv
            .get("measurename")
            .and_then(|m| measures.get(&m.to_ascii_lowercase()))
            .cloned()
            .unwrap_or(MeasureKind::Cpu);

        let accent_hex = kv
            .get("barcolor")
            .or_else(|| kv.get("linecolor"))
            .or_else(|| kv.get("fontcolor"))
            .map(|c| parse_rainmeter_color(c))
            .unwrap_or_else(|| "#38BDF8".to_string());

        let label = kv
            .get("prefix")
            .or_else(|| kv.get("text"))
            .cloned()
            .unwrap_or_else(|| section.to_string());

        let converted = match meter_type.to_ascii_lowercase().as_str() {
            "string" => MeterKind::Text {
                prefix: kv.get("prefix").cloned().unwrap_or_default(),
                measure: bound_measure,
                font_size: kv
                    .get("fontsize")
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(14.0),
            },
            "bar" => MeterKind::BarGraph {
                label,
                measure: bound_measure,
                accent_hex,
            },
            "roundline" => MeterKind::ArcGauge {
                label,
                measure: bound_measure,
                accent_hex,
            },
            "histogram" => MeterKind::Histogram {
                series: if matches!(bound_measure, MeasureKind::Memory) {
                    "mem".to_string()
                } else {
                    "cpu".to_string()
                },
                accent_hex,
            },
            "image" => MeterKind::Image {
                asset: kv
                    .get("imagename")
                    .cloned()
                    .unwrap_or_else(|| "icon.png".to_string()),
            },
            "shape" => MeterKind::Shape {
                radius: 12.0,
                fill_hex: accent_hex,
            },
            other => {
                warnings.push(format!(
                    "Section [{section}]: unsupported meter '{other}', skipped"
                ));
                continue;
            }
        };
        meters.push(converted);
    }

    let report = RainmeterImportReport {
        measures_parsed: measures.len(),
        meters_converted: meters.len(),
        warnings,
    };

    let layout = SkinLayout {
        name: skin_name.to_string(),
        author,
        widgets: vec![WidgetInstance {
            id: slugify(skin_name),
            title: skin_name.to_string(),
            x: 32.0,
            y: 48.0,
            width: max_x.clamp(220.0, 560.0),
            height: max_y.clamp(120.0, 420.0),
            material: SurfaceMaterial::Acrylic,
            opacity: 0.94,
            locked: false,
            visible: true,
            meters,
        }],
    };
    (layout, report)
}

fn parse_ini_sections(src: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut sections: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut current = String::new();
    for raw_line in src.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current = inner.trim().to_ascii_lowercase();
            sections.entry(current.clone()).or_default();
        } else if !current.is_empty()
            && let Some((k, v)) = line.split_once('=')
        {
            sections
                .entry(current.clone())
                .or_default()
                .insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    sections
}

/// Converts Rainmeter `R,G,B[,A]` or `RRGGBB` into `#RRGGBB`.
#[must_use]
pub fn parse_rainmeter_color(raw: &str) -> String {
    let clean = raw.trim();
    if let Some(hex) = clean.strip_prefix('#')
        && hex.len() >= 6
    {
        return format!("#{}", hex[..6].to_ascii_uppercase());
    }
    let parts: Vec<&str> = clean.split(',').collect();
    if parts.len() >= 3
        && let (Ok(r), Ok(g), Ok(b)) = (
            parts[0].trim().parse::<u8>(),
            parts[1].trim().parse::<u8>(),
            parts[2].trim().parse::<u8>(),
        )
    {
        return format!("#{r:02X}{g:02X}{b:02X}");
    }
    if clean.len() >= 6 && clean[..6].chars().all(|c| c.is_ascii_hexdigit()) {
        return format!("#{}", clean[..6].to_ascii_uppercase());
    }
    "#38BDF8".to_string()
}

fn slugify(name: &str) -> String {
    let out: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    out.trim_matches('-').to_string()
}

/// Imports a Rainmeter `.rmskin` ZIP package, extracting and converting every safe `.ini` skin entry.
///
/// Rejects path-traversal entries and skips files larger than 2 MiB to prevent ZIP bombs.
pub fn import_rainmeter_rmskin(
    rmskin_path: &std::path::Path,
) -> Result<Vec<(SkinLayout, RainmeterImportReport)>, String> {
    use std::io::Read;
    const MAX_INI_BYTES: u64 = 2 * 1024 * 1024;
    let file = std::fs::File::open(rmskin_path)
        .map_err(|e| format!("failed to open {}: {e}", rmskin_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("invalid .rmskin archive {}: {e}", rmskin_path.display()))?;

    let mut results = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("zip entry error at {i}: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("invalid entry name at {i}: {e}"))?
            .to_string();
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') {
            continue;
        }
        if !name.to_ascii_lowercase().ends_with(".ini") || entry.is_dir() {
            continue;
        }
        if entry.size() > MAX_INI_BYTES {
            continue;
        }
        let mut buf = String::new();
        entry
            .by_ref()
            .take(MAX_INI_BYTES)
            .read_to_string(&mut buf)
            .map_err(|e| format!("failed to read {name}: {e}"))?;
        let lower = buf.to_ascii_lowercase();
        if !lower.contains("[meter") && !lower.contains("[measure") {
            continue;
        }
        let skin_name = std::path::Path::new(&name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("ImportedSkin");
        results.push(import_rainmeter_ini(skin_name, &buf));
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_rainmeter_ini_measures_and_meters() {
        let ini = r#"
[Metadata]
Author=Rainmeter User

[MeasureCPU]
Measure=CPU

[MeasureRAM]
Measure=PhysicalMemory

[MeasureClock]
Measure=Time
Format=%H:%M

[MeterClock]
Meter=String
MeasureName=MeasureClock
FontSize=28
FontColor=56,189,248,255
X=10
Y=10

[MeterCPUBar]
Meter=Bar
MeasureName=MeasureCPU
BarColor=129,140,248
Prefix=CPU 
X=10
Y=60
W=200
H=10

[MeterRAMGauge]
Meter=Roundline
MeasureName=MeasureRAM
LineColor=52,211,153
X=10
Y=80
W=60
H=60
"#;
        let (layout, report) = import_rainmeter_ini("Classic Monitor", ini);
        assert_eq!(layout.author, "Rainmeter User");
        assert_eq!(report.measures_parsed, 3);
        assert_eq!(report.meters_converted, 3);
        assert!(report.warnings.is_empty());
        assert_eq!(layout.widgets[0].meters.len(), 3);
    }

    #[test]
    fn imports_rainmeter_rmskin_zip_and_blocks_traversal() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("demo.rmskin");
        let file = std::fs::File::create(&path).expect("create");
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();

        zip.start_file("Skins/Demo/Clock.ini", opts).expect("start");
        zip.write_all(b"[MeasureT]\nMeasure=Time\n[MeterT]\nMeter=String\nMeasureName=MeasureT\n")
            .expect("write");
        zip.start_file("../Evil.ini", opts).expect("start evil");
        zip.write_all(b"[MeasureC]\nMeasure=CPU\n[MeterC]\nMeter=Bar\n")
            .expect("write evil");
        zip.finish().expect("finish");

        let imported = import_rainmeter_rmskin(&path).expect("import rmskin");
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].0.name, "Clock");
        assert_eq!(imported[0].1.meters_converted, 1);
    }
}
