//! The host's async faces on the session's synchronous evaluation.

// region:    --- Modules

use std::sync::Arc;
use std::time::Duration;

use nu_protocol::Value;

use super::EmbeddedEngine;
use super::error::{EngineError, Result};
use super::gate::EvalClass;
use crate::session::blocking::on_pool;

// endregion: --- Modules

// region:    --- EmbeddedEngine: Evaluation

impl EmbeddedEngine {
    /// Run `source` as a plugin script and answer what it produced.
    ///
    /// The eval itself is synchronous, because nushell's is; this face hands it
    /// to the blocking pool, so no runtime thread ever parks inside a plugin.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError`] when the script does not parse, when a pipeline
    /// does not compile, when the script does not evaluate, when the session's
    /// cancel flag is set, or when the blocking pool does not answer.
    pub async fn eval_script(&self, source: &str) -> Result<Value> {
        let session = Arc::clone(&self.session);
        let source = source.to_string();
        on_pool(move || session.evaluate_script(&source)).await?
    }

    /// Call the plugin's own command `command` with `arguments`, and answer what
    /// it produced.
    ///
    /// This is the tool seam: a manifest declares a tool and its JSON-schema
    /// parameters, the host hands the model's JSON arguments here, and the
    /// engine binds them to the declared command's positional parameters in the
    /// order the script wrote them. The engine's own `SyntaxShape`s never leave
    /// this crate.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::MissingCommand`] when the script defines no such
    /// command, [`EngineError::Arguments`] when the arguments do not fit the
    /// command's parameters, or another [`EngineError`] when the call does not
    /// evaluate.
    /// `class` decides what may interrupt the call: the state's
    /// [`Signals`](nu_protocol::Signals) is swapped for the class's own for the
    /// length of the evaluation, under the lock the evaluation already holds,
    /// and restored afterwards. A tool call reads the turn's interrupt flag, so
    /// a cancelled turn still kills the process group its call started; a
    /// handler reads a flag nothing sets, so a turn cancel never takes a beat of
    /// its own with it.
    pub(crate) async fn eval_tool(
        &self,
        command: &str,
        arguments: serde_json::Value,
        class: EvalClass,
    ) -> Result<serde_json::Value> {
        let session = Arc::clone(&self.session);
        let command = command.to_string();
        on_pool(move || session.evaluate_tool(&command, &arguments, class)).await?
    }

    /// Call a lifecycle handler and answer what it produced, bounded by
    /// `timeout` of wall-clock time.
    ///
    /// A handler observes; it never holds a turn. The deadline is what keeps
    /// that true for a script that never returns: the call above is the same
    /// tool seam, and the wrapper bounds the wait rather than the work.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::Deadline`] when the handler is still running at
    /// `timeout`, and any [`EngineError`] the call itself answers.
    pub(crate) async fn eval_handler(
        &self,
        command: &str,
        arguments: serde_json::Value,
        timeout: Duration,
    ) -> Result<serde_json::Value> {
        match tokio::time::timeout(
            timeout,
            self.eval_tool(command, arguments, EvalClass::Lifecycle),
        )
        .await
        {
            Ok(answer) => answer,
            Err(_elapsed) => Err(EngineError::Deadline(timeout)),
        }
    }
}

// endregion: --- EmbeddedEngine: Evaluation
