//! Declarative GPU-rendered UI tree emitted by sandboxed `.pgplug` plugins.

use serde::{Deserialize, Serialize};

/// Hard ceiling on nodes per plugin frame to protect frame budget.
pub const MAX_UI_NODES: usize = 256;

/// Declarative widget node rendered natively by `egui` / `wgpu` (zero HTML/WebView).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiNode {
    /// Vertical stack.
    Column {
        /// Spacing in logical pixels.
        spacing: f32,
        /// Child nodes.
        children: Vec<UiNode>,
    },
    /// Horizontal stack.
    Row {
        /// Spacing in logical pixels.
        spacing: f32,
        /// Child nodes.
        children: Vec<UiNode>,
    },
    /// Text label.
    Text {
        /// Text content.
        value: String,
        /// Font size hint.
        size: f32,
        /// Optional hex color.
        color_hex: Option<String>,
    },
    /// Compact pill badge.
    Badge {
        /// Badge label.
        label: String,
        /// Accent hex color.
        color_hex: String,
    },
    /// Progress bar (`0.0..=1.0`).
    Progress {
        /// Optional label.
        label: String,
        /// Normalized fill value.
        value: f32,
        /// Bar accent color.
        color_hex: String,
    },
    /// Interactive button emitting an action ID back to the plugin.
    Button {
        /// Display label.
        label: String,
        /// Action identifier.
        action: String,
    },
    /// Horizontal rule divider.
    Divider,
}

impl UiNode {
    /// Counts total nodes in this subtree.
    #[must_use]
    pub fn node_count(&self) -> usize {
        match self {
            Self::Column { children, .. } | Self::Row { children, .. } => {
                1 + children.iter().map(Self::node_count).sum::<usize>()
            }
            _ => 1,
        }
    }
}
