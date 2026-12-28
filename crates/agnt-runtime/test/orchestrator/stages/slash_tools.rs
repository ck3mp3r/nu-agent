//! Unit tests for the `/tools` slash routing.
//!
//! The stage names the panel verb and nothing else: the surface that receives
//! the request owns what the panel looks like.

use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::sync::mpsc;

use crate::bus::{Bus, ControlRx, NarrationRx};
use crate::catalog::PickerCatalog;
use crate::conversation::runtime::PendingPermissions;
use crate::orchestrator::events::{UiRequestResponse, WorkerCommand};
use crate::orchestrator::stages::OrchestrationContext;
use crate::orchestrator::stages::slash::SlashStage;
use crate::orchestrator::submit_gate::SubmitGate;
use agnt_kernel::bus::{ControlCommand, NarrationEvent, SharedUiAction};
use agnt_kernel::plugin::PluginCommand;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixture

/// Everything `OrchestrationContext` borrows, owned by the test so `submit` can
/// build a fresh context per call.
struct Fixture {
    stage: SlashStage,
    worker_tx: mpsc::Sender<WorkerCommand>,
    worker_rx: mpsc::Receiver<WorkerCommand>,
    blocking_tx: mpsc::Sender<UiRequestResponse>,
    concurrent_tx: mpsc::Sender<UiRequestResponse>,
    bus: Bus,
    narration_rx: NarrationRx,
    control_rx: ControlRx,
    state: CtxState,
}

/// The mutable state a context reads and writes, kept apart from the channels so
/// `context` can borrow it disjointly from the stage and the receivers.
struct CtxState {
    worker_active: bool,
    catalog: PickerCatalog,
    pending: Option<PendingPermissions>,
    plugin_commands: Arc<BTreeMap<String, PluginCommand>>,
    plugin_gate: SubmitGate,
    mcp_connect_gate: SubmitGate,
}

impl Fixture {
    fn new() -> Self {
        let (worker_tx, worker_rx) = mpsc::channel::<WorkerCommand>(8);
        let (blocking_tx, _blocking_rx) = mpsc::channel::<UiRequestResponse>(8);
        let (concurrent_tx, _concurrent_rx) = mpsc::channel::<UiRequestResponse>(8);
        let bus = Bus::default();
        Self {
            stage: SlashStage,
            worker_tx,
            worker_rx,
            blocking_tx,
            concurrent_tx,
            narration_rx: bus.narration().subscribe(),
            control_rx: bus.control().subscribe(),
            bus,
            state: CtxState {
                worker_active: false,
                catalog: PickerCatalog::default(),
                pending: None,
                plugin_commands: Arc::new(BTreeMap::new()),
                plugin_gate: SubmitGate::default(),
                mcp_connect_gate: SubmitGate::default(),
            },
        }
    }

    /// Submit `text` on the command lane, the road a surface's submission takes.
    async fn submit(&mut self, text: &str) {
        let mut ctx = OrchestrationContext {
            worker_tx: &self.worker_tx,
            blocking_response_tx: &self.blocking_tx,
            concurrent_response_tx: &self.concurrent_tx,
            pending: &self.state.pending,
            worker_active: &mut self.state.worker_active,
            catalog: &mut self.state.catalog,
            plugin_commands: &mut self.state.plugin_commands,
            plugin_gate: &mut self.state.plugin_gate,
            mcp_connect_gate: &mut self.state.mcp_connect_gate,
            stream: self.bus.stream(),
            control: self.bus.control(),
            cancel: self.bus.cancel(),
            lifecycle: self.bus.lifecycle(),
            narration: self.bus.narration(),
            facts: self.bus.facts(),
            dispositions: self.bus.dispositions(),
        };
        ctx.submit_command(text.to_string(), &mut self.stage).await;
    }

    /// Every shared panel the stage asked a surface to open.
    fn take_panels(&mut self) -> Vec<SharedUiAction> {
        let mut out = Vec::new();
        while let Ok(command) = self.control_rx.try_recv() {
            if let ControlCommand::SharedUiAction { action } = command {
                out.push(action);
            }
        }
        out
    }

    /// Every narration warning the stage published.
    fn take_warnings(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(event) = self.narration_rx.try_recv() {
            if let NarrationEvent::SystemMessage { text, .. } = event {
                out.push(text);
            }
        }
        out
    }

    /// Whether the stage dispatched a turn.
    fn dispatched_a_turn(&mut self) -> bool {
        self.worker_rx.try_recv().is_ok()
    }
}

// endregion: --- Fixture

// region:    --- Tests

/// WHEN a surface submits `/tools`, THE SlashStage SHALL publish the
/// SharedUiAction::Tools panel request through request_panel and dispatch no turn.
#[tokio::test]
async fn test_orchestrator_slash_stage_slash_tools_panel_request() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new();

    // -- Exec
    fixture.submit("/tools").await;

    // -- Check
    assert_eq!(
        fixture.take_panels(),
        vec![SharedUiAction::Tools],
        "/tools names the Tools panel and nothing else"
    );
    assert!(!fixture.dispatched_a_turn(), "a panel request runs no turn");
    assert!(
        fixture.take_warnings().is_empty(),
        "/tools is a host command, not an unknown slash command"
    );
    Ok(())
}

/// WHEN a surface submits an unknown command, THE SlashStage SHALL keep its
/// "Unknown slash command" narration unchanged and open no panel.
#[tokio::test]
async fn test_orchestrator_slash_stage_unknown_command_narrated() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new();

    // -- Exec
    fixture.submit("/nope").await;

    // -- Check
    assert!(
        fixture.take_panels().is_empty(),
        "an unknown command opens no panel"
    );
    assert!(!fixture.dispatched_a_turn());
    assert_eq!(
        fixture.take_warnings(),
        vec!["Unknown slash command: /nope".to_string()]
    );
    Ok(())
}

// endregion: --- Tests
