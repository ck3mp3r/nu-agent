//! Shared fixtures for the engine tests.

use std::sync::Arc;

use crate::plugin::engine::error::EngineError;
use crate::plugin::engine::session::{ScriptValue, run_script};
use crate::plugin::engine::support::lock;
use crate::session::blocking::on_pool;

use super::EmbeddedEngine;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

impl EmbeddedEngine {
    /// Run `source` as a plugin script and answer what it produced.
    ///
    /// The eval itself is synchronous, because nushell's is; this seam hands it
    /// to the blocking pool, so no runtime thread ever parks inside a plugin.
    ///
    /// A test seam: a session's plugin is read through its declarations, so only
    /// a test sets a script up by evaluating its source.
    pub(crate) async fn eval_script(
        &self,
        source: &str,
    ) -> core::result::Result<ScriptValue, EngineError> {
        let session = Arc::clone(&self.session);
        let source = source.to_string();
        on_pool(move || {
            let mut state = lock(&session.state);
            let mut stack = lock(&session.stack);
            let (answer, _commands) = run_script(&mut state, &mut stack, &source, None)?;
            Ok(answer)
        })
        .await?
    }
}

/// Every command name the session exposes to a plugin script, as the script
/// itself asks: `scope commands` is the session's own answer, so the surface is
/// read through the engine a plugin runs in, not through a host-side probe.
///
/// The names come back as a list of strings; a name is the command as a script
/// writes it, the flags left off (`http get`).
pub(super) async fn surface(engine: &EmbeddedEngine) -> Result<Vec<String>> {
    let names = engine.eval_script("scope commands | get name").await?;
    names
        .as_list()?
        .iter()
        .map(|name| Ok(name.as_str()?.to_string()))
        .collect()
}

// endregion: --- Test Support
