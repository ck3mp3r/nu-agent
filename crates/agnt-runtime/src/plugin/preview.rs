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

use super::PluginEngine;
use super::engine::{EngineError, EvalClass};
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
/// renders the card, the deadline the call is bounded by, and whether the card
/// follows the display context.
#[derive(Clone)]
struct PluginPreview {
    engine: PluginEngine,
    command: String,
    timeout: Duration,
    /// Whether the tool opts into re-rendering on a resize or a theme change.
    /// Declaring a preview says a card is drawn; this says it changes with the
    /// width it is drawn into.
    redraw: bool,
}

/// One pending call the surface asks the session to re-render: its own call id,
/// the tool it names, and the arguments the model passed.
///
/// The surface owns the pending calls (its transcript does), so it names them;
/// the session owns the producers and the `redraw` opt-in, so it filters. The
/// call id is the surface's key, answered back unchanged with the new content.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingPreview {
    call_id: String,
    tool: String,
    arguments: String,
}

/// The surface-facing refresh entry: the pending cards a session can re-render.
///
/// A handle of one session's card producers, so a surface reads no manifest and
/// learns no preview type: it names the calls it holds, and the entry answers
/// the ones whose tool opted in.
#[derive(Clone, Default)]
pub struct PreviewRefresher {
    previews: PluginPreviews,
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
        engine: &PluginEngine,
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
                    redraw: tool.redraw,
                },
            );
        }
        self
    }
}

// endregion: --- PluginPreviews: Constructors

// region:    --- PendingPreview: Constructors

impl PendingPreview {
    /// The call `call_id` names, rendered by `tool` from `arguments`.
    pub fn new(
        call_id: impl Into<String>,
        tool: impl Into<String>,
        arguments: impl Into<String>,
    ) -> Self {
        Self {
            call_id: call_id.into(),
            tool: tool.into(),
            arguments: arguments.into(),
        }
    }
}

// endregion: --- PendingPreview: Constructors

// region:    --- PreviewRefresher: Constructors

impl PreviewRefresher {
    /// The refresh entry over `previews`.
    pub(crate) fn new(previews: PluginPreviews) -> Self {
        Self { previews }
    }
}

impl core::fmt::Debug for PreviewRefresher {
    /// The entry's shape, never a producer's: a surface that prints the handle
    /// learns how many tools it can re-render, not what any of them holds.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PreviewRefresher")
            .field("tools", &self.previews.tools.len())
            .finish()
    }
}

// endregion: --- PreviewRefresher: Constructors

// region:    --- PreviewRefresher: Accessors

impl PreviewRefresher {
    /// The refreshed card of every `calls` entry whose tool declares `redraw`,
    /// each as the call id the surface named and the content its plugin answered.
    ///
    /// A tool that declares no `redraw`, a builtin, and a tool whose plugin
    /// declares no `preview` answer nothing: their card is not the plugin's own
    /// render, so a resize cannot improve it. The re-run reads the session's
    /// display context, which is why the content follows the width the surface
    /// just published.
    pub async fn refresh(&self, calls: &[PendingPreview]) -> Vec<(String, String)> {
        let mut refreshed = Vec::new();
        for call in calls {
            if !self.previews.redraws(&call.tool) {
                continue;
            }
            let Ok(arguments) = serde_json::from_str(&call.arguments) else {
                continue;
            };
            let content = self
                .previews
                .ask_context(&call.tool, &arguments)
                .await
                .and_then(|context| context.preview);
            if let Some(content) = content {
                refreshed.push((call.call_id.clone(), content));
            }
        }
        refreshed
    }
}

// endregion: --- PreviewRefresher: Accessors

// region:    --- PluginPreviews: Accessors

impl PluginPreviews {
    /// Whether `tool`'s card follows the display context.
    ///
    /// A tool the map does not hold declares no `preview`, so its card is not the
    /// plugin's own render and answers no re-render — the same natural path that
    /// leaves a `redraw` with no `preview` inert.
    pub(crate) fn redraws(&self, tool: &str) -> bool {
        self.tools.get(tool).is_some_and(|preview| preview.redraw)
    }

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
            engine.eval_command(&command, arguments.clone(), EvalClass::Tool),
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
