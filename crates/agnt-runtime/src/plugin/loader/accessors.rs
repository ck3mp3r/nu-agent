//! What a surface reads off the host: the closure evaluator the runtime hands its
//! tools, the prompt filters, and the load summary it seeds its plugin view from.

use std::sync::Arc;

use crate::bus::FactRecord;
use crate::tools::closure::{ClosureEvaluator, NoopEvaluator};

use super::super::on_prompt::PluginPromptFilters;
use super::PluginHost;

// region:    --- PluginHost: Accessors

impl PluginHost {
    /// The session's closure evaluator: the embedded engine the plugins evaluate
    /// on, or an engine that evaluates nothing when the session loaded no plugin.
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

    /// The session's load summary: one record per plugin the host loaded or
    /// skipped, in load order.
    ///
    /// The facts concern replays nothing to a late subscriber, and the load runs
    /// before any surface subscribes, so a surface reads the summary here and
    /// seeds its plugin view from it.
    pub fn summary(&self) -> &[FactRecord] {
        &self.summary
    }
}

// endregion: --- PluginHost: Accessors
