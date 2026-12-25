//! Sandboxed Rhai scripting engine for `.pgplug` plugins.

use crate::capabilities::CapabilityGrantSet;
use crate::host::PluginError;
use crate::ui_tree::{MAX_UI_NODES, UiNode};
use data_engine::SensorSnapshot;
use rhai::{AST, Dynamic, Engine, Scope};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const MAX_KV_KEYS: usize = 64;
const MAX_KV_VALUE_LEN: usize = 1024;

/// Executes a Rhai plugin script with strict resource limits, capability gating,
/// optional persistent KV state (`state_get`/`state_set`), and optional action dispatch.
pub fn run_rhai_script(
    source: &str,
    grants: &CapabilityGrantSet,
    sensors: &SensorSnapshot,
    fft_peak: f32,
) -> Result<UiNode, PluginError> {
    let mut kv = BTreeMap::new();
    run_rhai_script_with_state(source, grants, sensors, fft_peak, &mut kv, None)
}

/// Executes a Rhai plugin script with mutable per-plugin KV state and optional UI button action.
pub fn run_rhai_script_with_state(
    source: &str,
    grants: &CapabilityGrantSet,
    sensors: &SensorSnapshot,
    fft_peak: f32,
    state: &mut BTreeMap<String, String>,
    action: Option<&str>,
) -> Result<UiNode, PluginError> {
    let mut engine = Engine::new();
    // Resource guardrails against runaway scripts.
    engine.set_max_operations(50_000);
    engine.set_max_expr_depths(32, 32);
    engine.set_max_call_levels(16);
    engine.set_max_array_size(128);
    engine.set_max_map_size(64);
    engine.set_max_string_size(4096);

    let cpu = if grants.can_read_sensors() {
        f64::from(sensors.cpu_total_percent)
    } else {
        0.0
    };
    let mem = if grants.can_read_sensors() {
        f64::from(sensors.memory_percent)
    } else {
        0.0
    };
    let can_sensors = grants.can_read_sensors();
    let net_down = if can_sensors {
        sensors.net_rx_bytes_per_sec as i64
    } else {
        0
    };
    let net_up = if can_sensors {
        sensors.net_tx_bytes_per_sec as i64
    } else {
        0
    };
    let battery = if can_sensors {
        i64::from(sensors.battery_percent.unwrap_or(100))
    } else {
        0
    };
    let uptime = if can_sensors {
        sensors.uptime_secs as i64
    } else {
        0
    };
    let can_fft = grants.can_read_audio_fft();
    let peak = if can_fft { f64::from(fft_peak) } else { 0.0 };
    let grants_http = grants.clone();

    engine.register_fn("get_cpu", move || -> f64 { cpu });
    engine.register_fn("get_ram", move || -> f64 { mem });
    engine.register_fn("get_net_down", move || -> i64 { net_down });
    engine.register_fn("get_net_up", move || -> i64 { net_up });
    engine.register_fn("get_battery", move || -> i64 { battery });
    engine.register_fn("get_uptime", move || -> i64 { uptime });
    engine.register_fn("get_fft_peak", move || -> f64 { peak });
    engine.register_fn("has_sensors", move || -> bool { can_sensors });
    engine.register_fn("has_audio_fft", move || -> bool { can_fft });
    engine.register_fn("can_http", move |domain: &str| -> bool {
        grants_http.can_http_get(domain)
    });

    let act = action.unwrap_or("").to_string();
    engine.register_fn("action_name", move || -> String { act.clone() });

    let kv = Arc::new(Mutex::new(state.clone()));
    let kv_get = Arc::clone(&kv);
    engine.register_fn("state_get", move |key: &str| -> String {
        kv_get
            .lock()
            .ok()
            .and_then(|m| m.get(key).cloned())
            .unwrap_or_default()
    });
    let kv_set = Arc::clone(&kv);
    engine.register_fn("state_set", move |key: &str, val: &str| {
        if let Ok(mut m) = kv_set.lock()
            && (m.contains_key(key) || m.len() < MAX_KV_KEYS)
        {
            let truncated: String = val.chars().take(MAX_KV_VALUE_LEN).collect();
            m.insert(key.chars().take(128).collect(), truncated);
        }
    });

    let emitted = Arc::new(Mutex::new(Vec::<UiNode>::new()));
    let e_text = Arc::clone(&emitted);
    engine.register_fn("ui_text", move |text: &str| {
        if let Ok(mut list) = e_text.lock()
            && list.len() < MAX_UI_NODES
        {
            list.push(UiNode::Text {
                value: text.to_string(),
                size: 13.0,
                color_hex: None,
            });
        }
    });

    let e_badge = Arc::clone(&emitted);
    engine.register_fn("ui_badge", move |label: &str, color_hex: &str| {
        if let Ok(mut list) = e_badge.lock()
            && list.len() < MAX_UI_NODES
        {
            list.push(UiNode::Badge {
                label: label.to_string(),
                color_hex: color_hex.to_string(),
            });
        }
    });

    let e_prog = Arc::clone(&emitted);
    engine.register_fn(
        "ui_progress",
        move |label: &str, value: f64, color_hex: &str| {
            if let Ok(mut list) = e_prog.lock()
                && list.len() < MAX_UI_NODES
            {
                list.push(UiNode::Progress {
                    label: label.to_string(),
                    value: (value as f32).clamp(0.0, 1.0),
                    color_hex: color_hex.to_string(),
                });
            }
        },
    );

    let e_btn = Arc::clone(&emitted);
    engine.register_fn("ui_button", move |label: &str, action: &str| {
        if let Ok(mut list) = e_btn.lock()
            && list.len() < MAX_UI_NODES
        {
            list.push(UiNode::Button {
                label: label.to_string(),
                action: action.to_string(),
            });
        }
    });

    let e_div = Arc::clone(&emitted);
    engine.register_fn("ui_divider", move || {
        if let Ok(mut list) = e_div.lock()
            && list.len() < MAX_UI_NODES
        {
            list.push(UiNode::Divider);
        }
    });

    let ast: AST = engine
        .compile(source)
        .map_err(|e| PluginError::Rhai(e.to_string()))?;
    let mut scope = Scope::new();
    let _: Dynamic = engine
        .eval_ast_with_scope(&mut scope, &ast)
        .map_err(|e| PluginError::Rhai(e.to_string()))?;

    if let Ok(updated) = kv.lock() {
        *state = updated.clone();
    }

    let children = emitted.lock().map(|g| g.clone()).unwrap_or_default();
    let tree = UiNode::Column {
        spacing: 6.0,
        children,
    };
    if tree.node_count() > MAX_UI_NODES {
        return Err(PluginError::UiLimitExceeded(tree.node_count()));
    }
    Ok(tree)
}
