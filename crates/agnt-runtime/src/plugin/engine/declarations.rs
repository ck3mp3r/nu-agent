//! What a plugin script declares: its manifest record and its commands.

// region:    --- Modules

use std::path::Path;

use nu_protocol::engine::Closure;
use nu_protocol::{ShellError, Span, Spanned, Value};

use super::EmbeddedEngine;
use super::error::{EngineError, Result};
use super::session::{call_command, run_script};
use super::support::lock;
use crate::plugin::declaration::{MANIFEST_COMMAND, ScriptDeclarations};
use crate::tools::closure::ClosureEvaluator;
use crate::tools::handler::nu_value_to_json;

// endregion: --- Modules

// region:    --- EmbeddedEngine: Declarations

impl EmbeddedEngine {
    /// Read the plugin script at `script` and answer the declarations it makes:
    /// the record its `plugin_manifest` command returns, as engine-neutral JSON,
    /// and the name of every command it defines.
    ///
    /// The record is converted here, once: the declaration layer and the manifest
    /// the host keeps carry JSON, so no engine type leaves this module. A record
    /// JSON has no form for fails the conversion and the load with it.
    ///
    /// The script is loaded from its own path, not from a bare string: the parser
    /// keeps that path as the base its `use` statements resolve against, so a
    /// plugin's `use helpers.nu *` finds the `helpers.nu` beside its `mod.nu`.
    ///
    /// Parsing and evaluation are nushell's own synchronous work, so this face is
    /// synchronous too: the host runs it on the blocking pool
    /// ([`crate::plugin::PluginHost`]), never on a runtime thread.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Read`] when the script cannot be read, any
    /// [`EngineError`] when the script does not parse or does not evaluate, an
    /// [`EngineError::Eval`] when the declared record has no JSON form, and
    /// [`EngineError::MissingCommand`] when the script defines no
    /// `plugin_manifest` command.
    pub(crate) fn declarations(&self, script: &Path) -> Result<ScriptDeclarations> {
        let source = std::fs::read_to_string(script).map_err(|error| EngineError::Read {
            path: script.display().to_string(),
            message: error.to_string(),
        })?;
        let commands = {
            let mut state = lock(&self.session.state);
            let mut stack = lock(&self.session.stack);
            let (_answer, commands) = run_script(&mut state, &mut stack, &source, Some(script))?;
            commands
        };
        let manifest = {
            let state = lock(&self.session.state);
            let stack = lock(&self.session.stack);
            let record = call_command(&state, &stack, MANIFEST_COMMAND, &serde_json::json!({}))?;
            nu_value_to_json(&record)
                .map_err(|error| EngineError::eval(ShellError::from(*error)))?
        };
        Ok(ScriptDeclarations { manifest, commands })
    }
}

// endregion: --- EmbeddedEngine: Declarations

// region:    --- ClosureEvaluator

impl ClosureEvaluator for EmbeddedEngine {
    fn get_span_contents(&self, span: Span) -> core::result::Result<Vec<u8>, String> {
        let state = lock(&self.session.state);
        Ok(state.get_span_contents(span).to_vec())
    }

    fn eval_closure(
        &self,
        closure: &Spanned<Closure>,
        positional: Vec<Value>,
        input: Option<Value>,
    ) -> core::result::Result<Value, String> {
        self.session
            .evaluate_closure(closure, positional, input)
            .map_err(|error| error.to_string())
    }
}

// endregion: --- ClosureEvaluator
