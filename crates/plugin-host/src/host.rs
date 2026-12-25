//! Unified plugin host coordinating `.pgplug` loading, capability checks, and execution.

use crate::capabilities::CapabilityGrantSet;
use crate::rhai_runtime::run_rhai_script;
use crate::ui_tree::UiNode;
use crate::wasm_runtime::run_wasm_module;
use data_engine::SensorSnapshot;
use parget_core::PackageManifest;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors raised while loading or executing sandboxed plugins.
#[derive(Debug, Error)]
pub enum PluginError {
    /// Rhai script compile/runtime error.
    #[error("rhai error: {0}")]
    Rhai(String),
    /// WebAssembly validation/execution/fuel error.
    #[error("wasm error: {0}")]
    Wasm(String),
    /// Plugin emitted too many UI nodes.
    #[error("plugin UI tree exceeded max node limit ({0})")]
    UiLimitExceeded(usize),
    /// Plugin ID not found in host.
    #[error("plugin not found: {0}")]
    NotFound(String),
    /// Invalid UTF-8 in script source.
    #[error("invalid UTF-8 in plugin script")]
    InvalidUtf8,
}

/// Supported sandboxed runtime backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginRuntime {
    /// Rhai script (`.rhai`).
    Rhai,
    /// WebAssembly module (`.wasm` / `.wat`).
    Wasm,
}

/// In-memory loaded plugin instance.
#[derive(Debug, Clone)]
pub struct LoadedPlugin {
    /// Package manifest metadata.
    pub manifest: PackageManifest,
    /// Selected runtime.
    pub runtime: PluginRuntime,
    /// Raw entry payload bytes (script source or WASM/WAT binary).
    pub payload: Vec<u8>,
    /// Explicitly approved capability grants.
    pub grants: CapabilityGrantSet,
    /// Whether plugin is currently enabled.
    pub enabled: bool,
}

/// Output produced by one sandboxed plugin tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginOutput {
    /// Plugin identifier.
    pub plugin_id: String,
    /// Rendered declarative UI tree.
    pub ui: UiNode,
    /// Optional numeric metric emitted by WASM modules.
    pub metric: Option<i32>,
}

/// Registry and execution coordinator for loaded `.pgplug` plugins.
#[derive(Debug, Default)]
pub struct PluginHost {
    plugins: Vec<LoadedPlugin>,
}

impl PluginHost {
    /// Creates an empty plugin host.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a loaded plugin with explicit user-approved capabilities.
    pub fn register(&mut self, plugin: LoadedPlugin) {
        self.plugins.retain(|p| p.manifest.id != plugin.manifest.id);
        self.plugins.push(plugin);
    }

    /// Lists all loaded plugins.
    #[must_use]
    pub fn list(&self) -> &[LoadedPlugin] {
        &self.plugins
    }

    /// Executes a single plugin safely under its granted capability set.
    pub fn execute(
        &self,
        plugin_id: &str,
        sensors: &SensorSnapshot,
        fft_peak: f32,
    ) -> Result<PluginOutput, PluginError> {
        let plugin = self
            .plugins
            .iter()
            .find(|p| p.manifest.id == plugin_id)
            .ok_or_else(|| PluginError::NotFound(plugin_id.to_string()))?;

        match plugin.runtime {
            PluginRuntime::Rhai => {
                let src =
                    std::str::from_utf8(&plugin.payload).map_err(|_| PluginError::InvalidUtf8)?;
                let ui = run_rhai_script(src, &plugin.grants, sensors, fft_peak)?;
                Ok(PluginOutput {
                    plugin_id: plugin.manifest.id.clone(),
                    ui,
                    metric: None,
                })
            }
            PluginRuntime::Wasm => {
                let input = if plugin.grants.can_read_sensors() {
                    sensors.cpu_total_percent.round() as i32
                } else {
                    0
                };
                let (api_ver, metric) = run_wasm_module(&plugin.payload, input)?;
                let ui = UiNode::Column {
                    spacing: 4.0,
                    children: vec![
                        UiNode::Badge {
                            label: format!("WASM v{api_ver}"),
                            color_hex: "#818CF8".to_string(),
                        },
                        UiNode::Progress {
                            label: format!("{}: {metric}%", plugin.manifest.name),
                            value: (metric as f32 / 100.0).clamp(0.0, 1.0),
                            color_hex: "#38BDF8".to_string(),
                        },
                    ],
                };
                Ok(PluginOutput {
                    plugin_id: plugin.manifest.id.clone(),
                    ui,
                    metric: Some(metric),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parget_core::{Capability, PackageKind};

    fn sample_manifest(id: &str, entry: &str) -> PackageManifest {
        PackageManifest {
            kind: PackageKind::Plug,
            id: id.to_string(),
            name: "Test Plugin".to_string(),
            version: "1.0.0".to_string(),
            author: "Mayank Meena".to_string(),
            description: "Sandbox test".to_string(),
            license: "MIT".to_string(),
            entry: entry.to_string(),
            preview: None,
            min_parget_version: None,
            capabilities: vec![Capability::ReadSensors],
            settings: vec![],
            tags: vec![],
        }
    }

    #[test]
    fn executes_sandboxed_rhai_and_wasm_plugins() {
        let mut host = PluginHost::new();
        let sensors = SensorSnapshot {
            cpu_total_percent: 42.0,
            memory_percent: 61.0,
            ..SensorSnapshot::default()
        };

        let rhai_src = r##"
            let cpu = get_cpu();
            ui_badge("Focus", "#38BDF8");
            ui_progress("CPU", cpu / 100.0, "#818CF8");
            if can_http("evil.test") {
                ui_text("DENIED");
            }
        "##;
        host.register(LoadedPlugin {
            manifest: sample_manifest("test.rhai", "plugin.rhai"),
            runtime: PluginRuntime::Rhai,
            payload: rhai_src.as_bytes().to_vec(),
            grants: CapabilityGrantSet::from_iter([Capability::ReadSensors]),
            enabled: true,
        });
        let out = host.execute("test.rhai", &sensors, 0.5).expect("rhai exec");
        assert!(out.ui.node_count() >= 3);

        let wat = r#"
            (module
              (func (export "parget_api_version") (result i32) (i32.const 1))
              (func (export "parget_render_metric") (param i32) (result i32)
                (i32.add (local.get 0) (i32.const 10)))
            )
        "#;
        host.register(LoadedPlugin {
            manifest: sample_manifest("test.wasm", "plugin.wat"),
            runtime: PluginRuntime::Wasm,
            payload: wat.as_bytes().to_vec(),
            grants: CapabilityGrantSet::from_iter([Capability::ReadSensors]),
            enabled: true,
        });
        let wasm_out = host.execute("test.wasm", &sensors, 0.0).expect("wasm exec");
        assert_eq!(wasm_out.metric, Some(52));
    }
}
