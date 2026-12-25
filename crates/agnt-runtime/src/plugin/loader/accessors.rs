//! What a surface reads off the host: the closure evaluator the runtime hands its
//! tools, the prompt filters, the slash command registry, and the load summary it
//! seeds its plugin view from.

use std::collections::BTreeMap;
use std::sync::Arc;

use agnt_kernel::plugin::PluginCommand;

use crate::bus::FactRecord;
use crate::tools::closure::{ClosureEvaluator, NoopEvaluator};

use super::super::host::DisplayContext;
use super::super::on_prompt::PluginPromptFilters;
use super::super::preview::{PluginPreviews, PreviewRefresher};
use super::PluginHost;

// region:    --- PluginHost: Accessors

impl PluginHost {
    /// The session's closure evaluator: the script engine the session's plugins
    /// load into, or an engine that evaluates nothing when the session loaded no
    /// plugin.
    ///
    /// A plugin script's own tools run through the declared-command seam, so an
    /// engine answers the unavailable failure for any closure name.
    pub fn evaluator(&self) -> Arc<dyn ClosureEvaluator> {
        match &self.engine {
            Some(engine) => Arc::new(engine.clone()),
            None => Arc::new(NoopEvaluator),
        }
    }

    /// The session's prompt filters, in the order their plugins were declared.
    pub(crate) fn prompt(&self) -> &PluginPromptFilters {
        &self.prompt
    }

    /// The session's slash command registry: every command the loaded plugins
    /// declared, keyed by the name the surface renders with a `/`.
    ///
    /// The registry is what the submit stage resolves a `/` input against, so a
    /// surface lists and dispatches from this one map and never from a script.
    pub fn commands(&self) -> &BTreeMap<String, PluginCommand> {
        &self.commands
    }

    /// The session's load summary: one record per plugin the host loaded or
    /// skipped, in load order.
    ///
    /// The facts concern replays nothing to a late subscriber, and the load runs
    /// before any surface subscribes, so a surface reads the summary here and
    /// seeds its plugin view from it.
    pub fn summary(&self) -> &[FactRecord] {
        &self.summary
    }

    /// The pre-gate card producers the loaded plugins declare, keyed by tool name.
    ///
    /// The permission resolver takes this map and asks it for a tool's card before
    /// the gate: a plugin tool whose manifest names a `preview` is rendered by its
    /// own script, and a tool with no entry has no card.
    pub(crate) fn previews(&self) -> PluginPreviews {
        self.previews.clone()
    }

    /// The session's preview refresh entry: the pending cards a surface may ask
    /// it to re-render, filtered by each tool's `redraw` opt-in.
    pub(crate) fn preview_refresher(&self) -> PreviewRefresher {
        PreviewRefresher::new(self.previews.clone())
    }

    /// The session's display context: the viewport width and the resolved palette
    /// every engine the host built answers `agent-config` from.
    ///
    /// The surface takes the handle once and keeps it current, so the value a
    /// plugin reads is the one its session is drawing with.
    pub(crate) fn display(&self) -> DisplayContext {
        self.display.clone()
    }
}

// endregion: --- PluginHost: Accessors
