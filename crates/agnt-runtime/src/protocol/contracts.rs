// region:    --- Modules

use nu_protocol::Span;

use crate::conversation::turn::TurnEnd;
use crate::orchestrator::events::OrchestratorEvent;

// endregion: --- Modules

/// The panels every surface shares — the kernel's own closed set, re-exported
/// so the surfaces keep one import path for it.
pub use agnt_kernel::bus::SharedUiAction;

/// The usability of one MCP server — the runtime's own vocabulary, re-exported
/// here so the contract module hands out every ui-facing type it names.
pub use crate::protocol::McpUsabilityState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpToggleRequest {
    pub server_name: String,
    pub enable: bool,
}

pub trait UserInputUi {
    fn event_sender(&self) -> &tokio::sync::mpsc::Sender<OrchestratorEvent>;
}

/// Minimal runtime required for a single turn. Used by run_single_turn.
pub trait CoreRuntime {
    fn execute_turn(
        &mut self,
        prompt: String,
        context: Option<String>,
        span: Span,
        // The external task that queued this prompt, or `None` for a user
        // submit. It is the turn's own spine attribution.
        task_id: Option<String>,
    ) -> impl std::future::Future<Output = TurnEnd> + Send;
}
