//! The plugin engine's script-tool evaluator: the runtime's neutral closure
//! seam, answered by the plugin's own engine.
//!
//! The runtime's registry holds a script tool's parameters alone; the closure
//! handle is the engine's own value, so it lives here beside the engine that
//! evaluates it. One conversion happens at this edge: the call's JSON arguments
//! become the engine's positional values, and the engine's answer becomes JSON.

// region:    --- Modules

use std::collections::HashMap;

use agnt_runtime::RuntimeError;
use agnt_runtime::tools::closure::ClosureEvaluator;
use nu_plugin::EngineInterface;

use super::closure_support::{ResolvedClosure, nu_value_to_json};

// endregion: --- Modules

// region:    --- Types

/// The script-tool evaluator a plugin session runs on: the closures the
/// session registered, keyed by tool name, evaluated by the plugin's engine.
pub(crate) struct NuClosureEvaluator {
    engine: EngineInterface,
    closures: HashMap<String, ResolvedClosure>,
}

// endregion: --- Types

// region:    --- NuClosureEvaluator

impl NuClosureEvaluator {
    /// An evaluator over `engine` holding `closures`, keyed by tool name.
    pub(crate) fn new(
        engine: EngineInterface,
        closures: impl IntoIterator<Item = (String, ResolvedClosure)>,
    ) -> Self {
        Self {
            engine,
            closures: closures.into_iter().collect(),
        }
    }
}

impl ClosureEvaluator for NuClosureEvaluator {
    /// Run the closure registered under `name` with `args` bound to its
    /// parameters, and answer its result as JSON.
    fn eval_tool(
        &self,
        name: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, RuntimeError> {
        let Some(resolved) = self.closures.get(name) else {
            return Err(RuntimeError::Custom(format!(
                "no script tool `{name}` is registered on this engine"
            )));
        };
        let positional = resolved.positional_args(args).map_err(|error| {
            RuntimeError::Custom(format!(
                "Tool '{name}' arguments do not fit the closure: {error}"
            ))
        })?;
        let value = self
            .engine
            .eval_closure(&resolved.closure, positional, None)
            .map_err(|error| RuntimeError::Custom(format!("Closure execution failed: {error}")))?;
        nu_value_to_json(&value).map_err(|error| {
            RuntimeError::Custom(format!(
                "the script tool `{name}` answered a value with no JSON form: {error}"
            ))
        })
    }
}

// endregion: --- NuClosureEvaluator
