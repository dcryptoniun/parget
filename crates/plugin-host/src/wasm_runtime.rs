//! Fuel-metered WebAssembly (`wasmi`) sandbox for `.pgplug` plugins.

use crate::host::PluginError;
use wasmi::{Config, Engine, Linker, Module, Store};

/// Default instruction fuel granted per plugin invocation.
pub const DEFAULT_WASM_FUEL: u64 = 100_000;

/// Executes a sandboxed WASM/WAT module returning its API version and rendered metric.
///
/// Expected optional exports:
/// - `parget_api_version() -> i32`
/// - `parget_render_metric(input: i32) -> i32`
pub fn run_wasm_module(bytes: &[u8], input_metric: i32) -> Result<(i32, i32), PluginError> {
    let mut cfg = Config::default();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg);
    let module = Module::new(&engine, bytes).map_err(|e| PluginError::Wasm(e.to_string()))?;

    let mut store = Store::new(&engine, ());
    store
        .set_fuel(DEFAULT_WASM_FUEL)
        .map_err(|e| PluginError::Wasm(e.to_string()))?;

    let linker = <Linker<()>>::new(&engine);
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|e| PluginError::Wasm(e.to_string()))?;

    let api_version = match instance.get_typed_func::<(), i32>(&store, "parget_api_version") {
        Ok(func) => func
            .call(&mut store, ())
            .map_err(|e| PluginError::Wasm(e.to_string()))?,
        Err(_) => 1,
    };

    let metric_out = match instance.get_typed_func::<i32, i32>(&store, "parget_render_metric") {
        Ok(func) => func
            .call(&mut store, input_metric)
            .map_err(|e| PluginError::Wasm(e.to_string()))?,
        Err(_) => input_metric,
    };

    Ok((api_version, metric_out))
}
