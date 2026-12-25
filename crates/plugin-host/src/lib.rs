#![forbid(unsafe_code)]
//! Zero-WebView sandboxed plugin runtime for `.pgplug` packages.
//!
//! Supports fuel-metered **WebAssembly** (`wasmi`, accepting `.wasm` or `.wat`) and
//! resource-limited **Rhai** scripts emitting declarative GPU-rendered [`UiNode`] trees,
//! gated by explicit [`CapabilityGrantSet`] permissions.

pub mod capabilities;
pub mod host;
pub mod rhai_runtime;
pub mod ui_tree;
pub mod wasm_runtime;

pub use capabilities::{CapabilityGrantSet, domain_matches};
pub use host::{LoadedPlugin, PluginError, PluginHost, PluginOutput, PluginRuntime};
pub use ui_tree::{MAX_UI_NODES, UiNode};
