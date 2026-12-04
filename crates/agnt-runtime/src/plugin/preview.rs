//! The pre-gate card a plugin tool declares: the `preview` command its manifest
//! names, and the engine that declared it.
//!
//! A plugin tool's card is the plugin's own terminal rendering of the arguments
//! the model passed, so the host calls the script rather than deriving a picture
//! here. What this module owns is the map: one entry per tool whose manifest
//! named a `preview`, built at load and asked before the gate.

// region:    --- Modules

use std::collections::HashMap;
use std::time::Duration;

use agnt_kernel::BuiltinKind;
use agnt_kernel::plugin::PluginTool;
use serde_json::Value as JsonValue;

use super::engine::{EmbeddedEngine, EngineError, EvalClass};
use crate::tools::authz::AskContext;
use crate::tools::handler::pre_authorize::nu_command;

// endregion: --- Modules

// region:    --- Types

/// The pre-gate card producers a session's plugins declare, keyed by tool name.
///
/// One entry per tool whose manifest names a `preview` command. The permission
/// resolver holds a clone and asks for a tool's card before the gate; a tool with
/// no entry has no card, which is what a manifest without a `preview` declares.
#[derive(Clone, Default)]
pub(crate) struct PluginPreviews {
    tools: HashMap<String, PluginPreview>,
}

/// One tool's card producer: the engine that declared the tool, the command that
/// renders the card, and the deadline the call is bounded by.
#[derive(Clone)]
struct PluginPreview {
    engine: EmbeddedEngine,
    command: String,
    timeout: Duration,
}

// endregion: --- Types

// region:    --- PluginPreviews: Constructors

impl PluginPreviews {
    /// This map plus the card every tool in `tools` declares, rendered on `engine`
    /// and bounded by `timeout`.
    ///
    /// A tool whose manifest names no `preview` adds nothing: the plugin declared
    /// no card for it, and the gate asks for none.
    pub(crate) fn append_tools(
        mut self,
        tools: &[PluginTool],
        engine: &EmbeddedEngine,
        timeout: Duration,
    ) -> Self {
        for tool in tools {
            let Some(command) = &tool.preview else {
                continue;
            };
            self.tools.insert(
                tool.name.clone(),
                PluginPreview {
                    engine: engine.clone(),
                    command: command.clone(),
                    timeout,
                },
            );
        }
        self
    }
}

// endregion: --- PluginPreviews: Constructors

// region:    --- PluginPreviews: Accessors

impl PluginPreviews {
    /// The card `tool` declares for `arguments`, when its plugin declares one.
    ///
    /// The preview command runs under the turn's own interrupt class — the class
    /// a tool call runs under, so a cancelled turn stops the card's rendering at
    /// the next signal check instead of holding the session's evaluation lock to
    /// the end of the script — and under the deadline a plugin's beats run under.
    /// A preview that fails or times out, or answers something other than text,
    /// is logged and answers no card: the gate still runs, exactly as it did
    /// before the plugin declared a preview.
    pub(crate) async fn ask_context(
        &self,
        tool: &str,
        arguments: &JsonValue,
    ) -> Option<AskContext> {
        let preview = self.tools.get(tool)?;
        let engine = preview.engine.clone();
        let command = preview.command.clone();
        let timeout = preview.timeout;
        // The deadline is the handler's, the class is the tool's: `eval_handler`
        // owns the first and fixes the second to the never-interruptible
        // lifecycle class, so the bounded call is spelled here.
        let answer = tokio::time::timeout(
            timeout,
            engine.eval_tool(&command, arguments.clone(), EvalClass::Tool),
        )
        .await;
        let answer = match answer {
            Ok(answer) => answer,
            Err(_elapsed) => Err(EngineError::Deadline(timeout)),
        };
        let answer = match answer {
            Ok(answer) => answer,
            Err(error) => {
                log::warn!(
                    "the preview `{}` of the tool `{tool}` answered no card: {error}",
                    command
                );
                return None;
            }
        };
        let Some(rendered) = answer.as_str() else {
            log::warn!(
                "the preview `{}` of the tool `{tool}` answered no text",
                command
            );
            return None;
        };
        Some(AskContext {
            preview: Some(rendered.to_string()),
            shows_preview: true,
        })
    }

    /// The card content a replayed call carries: its own render re-run over the
    /// call's stored arguments.
    ///
    /// A `nu` call needs no engine: its command is pure data, read by the same
    /// extraction the gate-time producer runs. A resident plugin tool re-runs
    /// its `preview` command, under the deadline and the interrupt class the
    /// live gate uses. Every other tool answers no content — `edit` plans no
    /// diff for a replay, and a tool this session did not declare has no render
    /// to run — so the record keeps its facts and no card.
    pub(crate) async fn replay_content(&self, tool: &str, arguments: &str) -> Option<String> {
        let arguments: JsonValue = serde_json::from_str(arguments).ok()?;
        if tool
            .parse::<BuiltinKind>()
            .ok()
            .is_some_and(|kind| kind == BuiltinKind::Nu)
        {
            return arguments.as_object().and_then(nu_command);
        }
        self.ask_context(tool, &arguments)
            .await
            .and_then(|context| context.preview)
    }
}

// endregion: --- PluginPreviews: Accessors
