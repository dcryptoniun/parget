//! Native IPC workspace parsers for GlazeWM and Komorebi tiling window managers.

use serde::{Deserialize, Serialize};

/// Supported tiling window manager IPC providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TwmProvider {
    /// GlazeWM IPC (`ws://localhost:6123` / JSON events).
    GlazeWm,
    /// Komorebi IPC (`komorebi-state` JSON snapshots).
    Komorebi,
}

/// Normalized workspace indicator rendered in Parget Top Bar / Dock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    /// Workspace identifier or number.
    pub id: String,
    /// Display label.
    pub label: String,
    /// True if currently focused.
    pub focused: bool,
    /// True if workspace contains at least one window.
    pub occupied: bool,
    /// Optional monitor index or name.
    pub monitor: Option<String>,
}

/// Parses a GlazeWM `query workspaces` JSON response into normalized [`WorkspaceInfo`] items.
#[must_use]
pub fn parse_glazewm_workspaces(json_payload: &str) -> Vec<WorkspaceInfo> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_payload) else {
        return Vec::new();
    };
    let arr = val
        .pointer("/data/workspaces")
        .or_else(|| val.get("workspaces"))
        .and_then(serde_json::Value::as_array);
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .map(|ws| {
            let name = ws
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?")
                .to_string();
            let display = ws
                .get("displayName")
                .and_then(serde_json::Value::as_str)
                .unwrap_or(&name)
                .to_string();
            let focused = ws
                .get("hasFocus")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let children_len = ws
                .get("children")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            WorkspaceInfo {
                id: name,
                label: display,
                focused,
                occupied: children_len > 0 || focused,
                monitor: ws
                    .get("parentId")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
            }
        })
        .collect()
}

/// Parses a Komorebi `state` JSON payload into normalized [`WorkspaceInfo`] items.
#[must_use]
pub fn parse_komorebi_workspaces(json_payload: &str) -> Vec<WorkspaceInfo> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_payload) else {
        return Vec::new();
    };
    let Some(monitors) = val
        .pointer("/monitors/elements")
        .and_then(serde_json::Value::as_array)
    else {
        return Vec::new();
    };
    let focused_mon_idx = val
        .pointer("/monitors/focused")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize;

    let mut out = Vec::new();
    for (m_idx, mon) in monitors.iter().enumerate() {
        let focused_ws = mon
            .pointer("/workspaces/focused")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as usize;
        let Some(ws_list) = mon
            .pointer("/workspaces/elements")
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        for (w_idx, ws) in ws_list.iter().enumerate() {
            let label = ws
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map_or_else(|| (w_idx + 1).to_string(), str::to_string);
            let containers = ws
                .pointer("/containers/elements")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len);
            out.push(WorkspaceInfo {
                id: format!("m{m_idx}-w{w_idx}"),
                label,
                focused: m_idx == focused_mon_idx && w_idx == focused_ws,
                occupied: containers > 0,
                monitor: Some(format!("MONITOR{}", m_idx + 1)),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_glazewm_and_komorebi_json() {
        let g = r#"{"data":{"workspaces":[{"name":"1","displayName":"Dev","hasFocus":true,"children":[{}]},{"name":"2","hasFocus":false,"children":[]}]}}"#;
        let gw = parse_glazewm_workspaces(g);
        assert_eq!(gw.len(), 2);
        assert!(gw[0].focused);
        assert_eq!(gw[0].label, "Dev");
        assert!(!gw[1].occupied);

        let k = r#"{"monitors":{"focused":0,"elements":[{"workspaces":{"focused":1,"elements":[{"name":"I","containers":{"elements":[{}]}},{"name":"II","containers":{"elements":[]}}]}}]}}"#;
        let kw = parse_komorebi_workspaces(k);
        assert_eq!(kw.len(), 2);
        assert!(kw[0].occupied);
        assert!(kw[1].focused);
    }
}
