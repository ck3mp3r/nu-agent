//! What a plugin script declares: its manifest record and its commands.

// region:    --- Modules

use std::path::Path;

use nu_protocol::ShellError;
use nu_protocol::shell_error::generic::GenericError;

use super::EmbeddedEngine;
use super::error::{EngineError, Result};
use super::session::{call_command, run_script};
use super::support::lock;
use crate::error::RuntimeError;
use crate::plugin::declaration::{
    DeclarationError, DeclarationSource, MANIFEST_COMMAND, ScriptDeclarations,
};
use crate::plugin::json::json_of;
use crate::tools::closure::ClosureEvaluator;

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
            json_of(&record).ok_or_else(|| {
                EngineError::eval(ShellError::from(GenericError::new(
                    "Unsupported value type",
                    "the declared manifest record has no JSON form",
                    record.span(),
                )))
            })?
        };
        Ok(ScriptDeclarations { manifest, commands })
    }
}

// endregion: --- EmbeddedEngine: Declarations

// region:    --- DeclarationSource

/// The production declaration source: the embedded engine reads the script.
///
/// A failure maps onto [`DeclarationError::Script`] — the script could not be
/// read or did not declare itself — so the declaration layer keeps its own error
/// family and the host has one failure to log.
impl DeclarationSource for EmbeddedEngine {
    fn declare(&self, script: &Path) -> core::result::Result<ScriptDeclarations, DeclarationError> {
        self.declarations(script)
            .map_err(|error| DeclarationError::Script {
                path: script.display().to_string(),
                message: error.to_string(),
            })
    }
}

// endregion: --- DeclarationSource

// region:    --- ClosureEvaluator

impl ClosureEvaluator for EmbeddedEngine {
    /// A plugin script's own tools run through the declared-command seam
    /// ([`Self::eval_command`]), never through a closure: this engine registers
    /// no closure, so a call on the closure seam answers the unavailable failure.
    fn eval_tool(
        &self,
        name: &str,
        _args: &serde_json::Value,
    ) -> core::result::Result<serde_json::Value, RuntimeError> {
        Err(RuntimeError::Custom(format!(
            "no script tool `{name}` is registered on this engine"
        )))
    }
}

// endregion: --- ClosureEvaluator
