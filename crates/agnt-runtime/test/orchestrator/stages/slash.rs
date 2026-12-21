//! Unit tests for the slash stage.
//!
//! The stage is the one accept boundary for a surface submission: it resolves a
//! registered plugin command before it parses a host command, and it dispatches
//! the composed text as an ordinary turn. A submission that carries a task id
//! belongs to an external task, so it never resolves.

use std::collections::BTreeMap;
use std::sync::Arc;

use nu_protocol::Span;
use tokio::sync::mpsc;

use crate::bus::{Bus, ControlRx, LifecycleRx, NarrationRx};
use crate::catalog::PickerCatalog;
use crate::conversation::runtime::PendingPermissions;
use crate::orchestrator::events::{UiRequestResponse, WorkerCommand};
use crate::orchestrator::stages::slash::SlashStage;
use crate::orchestrator::stages::{OrchestrationContext, SlashHandler};
use crate::orchestrator::submit_gate::SubmitGate;
use agnt_kernel::bus::{ControlCommand, LifecycleEvent, NarrationEvent, SharedUiAction};
use agnt_kernel::plugin::PluginCommand;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const TEAM_INSTRUCTION: &str = "Coordinate the team on the request.";

// region:    --- Fixture

/// The lane a surface submission arrived on: the two roads into the stage.
#[derive(Clone, Copy)]
enum Lane {
    Prompt,
    Command,
}

/// Everything `OrchestrationContext` borrows, owned by the test so `submit` can
/// build a fresh context per call.
struct Fixture {
    stage: SlashStage,
    worker_tx: mpsc::Sender<WorkerCommand>,
    worker_rx: mpsc::Receiver<WorkerCommand>,
    blocking_tx: mpsc::Sender<UiRequestResponse>,
    concurrent_tx: mpsc::Sender<UiRequestResponse>,
    bus: Bus,
    lifecycle_rx: LifecycleRx,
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
    fn new(plugin_commands: BTreeMap<String, PluginCommand>) -> Self {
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
            lifecycle_rx: bus.lifecycle().subscribe(),
            narration_rx: bus.narration().subscribe(),
            control_rx: bus.control().subscribe(),
            bus,
            state: CtxState {
                worker_active: false,
                catalog: PickerCatalog::default(),
                pending: None,
                plugin_commands: Arc::new(plugin_commands),
                plugin_gate: SubmitGate::default(),
                mcp_connect_gate: SubmitGate::default(),
            },
        }
    }

    /// Submit `text` on `lane`, through the handler production uses for it.
    async fn submit(&mut self, lane: Lane, text: &str) {
        let mut ctx = make_ctx(
            &self.worker_tx,
            &self.blocking_tx,
            &self.concurrent_tx,
            &self.bus,
            &mut self.state,
        );
        match lane {
            Lane::Prompt => {
                let mut deferred = None;
                ctx.submit_prompt(text.to_string(), &mut self.stage, &(), &mut deferred)
                    .await;
            }
            Lane::Command => ctx.submit_command(text.to_string(), &mut self.stage).await,
        }
    }

    /// Submit `text` as the prompt of the external task `task_id`.
    ///
    /// The external queue dispatches an attributed prompt by calling the stage
    /// with the task's id, so that is the road this test takes.
    async fn submit_for_task(&mut self, text: &str, task_id: &str) {
        let mut ctx = make_ctx(
            &self.worker_tx,
            &self.blocking_tx,
            &self.concurrent_tx,
            &self.bus,
            &mut self.state,
        );
        self.stage
            .handle(text.to_string(), Some(task_id.to_string()), None, &mut ctx)
            .await;
    }

    /// Every `ExecuteTurn` the stage dispatched, as `(prompt, task_id, payload)`.
    fn take_turns(&mut self) -> Vec<(String, Option<String>, Option<String>)> {
        let mut out = Vec::new();
        while let Ok(command) = self.worker_rx.try_recv() {
            if let WorkerCommand::ExecuteTurn {
                prompt,
                task_id,
                payload,
                ..
            } = command
            {
                out.push((prompt, task_id, payload));
            }
        }
        out
    }

    /// Every lifecycle event the stage published.
    fn take_lifecycle(&mut self) -> Vec<LifecycleEvent> {
        let mut out = Vec::new();
        while let Ok(event) = self.lifecycle_rx.try_recv() {
            out.push(event);
        }
        out
    }

    /// The `PromptSubmitted` rows the stage published, as `(text, task_id)`.
    fn take_prompt_rows(&mut self) -> Vec<(String, Option<String>)> {
        self.take_lifecycle()
            .into_iter()
            .filter_map(|event| match event {
                LifecycleEvent::PromptSubmitted { text, task_id, .. } => Some((text, task_id)),
                _ => None,
            })
            .collect()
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
}

/// A context borrowing the test's channels, bus, and state.
fn make_ctx<'a>(
    worker_tx: &'a mpsc::Sender<WorkerCommand>,
    blocking_tx: &'a mpsc::Sender<UiRequestResponse>,
    concurrent_tx: &'a mpsc::Sender<UiRequestResponse>,
    bus: &'a Bus,
    state: &'a mut CtxState,
) -> OrchestrationContext<'a> {
    OrchestrationContext {
        worker_tx,
        blocking_response_tx: blocking_tx,
        concurrent_response_tx: concurrent_tx,
        pending: &state.pending,
        worker_active: &mut state.worker_active,
        catalog: &mut state.catalog,
        plugin_commands: &mut state.plugin_commands,
        plugin_gate: &mut state.plugin_gate,
        mcp_connect_gate: &mut state.mcp_connect_gate,
        span: Span::test_data(),
        stream: bus.stream(),
        control: bus.control(),
        cancel: bus.cancel(),
        lifecycle: bus.lifecycle(),
        narration: bus.narration(),
        facts: bus.facts(),
        dispositions: bus.dispositions(),
    }
}

/// A registry holding `team`, whose instruction is the composition's head.
fn team_registry() -> BTreeMap<String, PluginCommand> {
    let command = PluginCommand {
        name: "team".to_string(),
        description: "Coordinate the team".to_string(),
        instruction: TEAM_INSTRUCTION.to_string(),
        tools: Vec::new(),
    };
    BTreeMap::from([(command.name.clone(), command)])
}

// endregion: --- Fixture

// region:    --- Tests

/// WHEN a `task_id: None` submission names a registered command with arguments,
/// THE SlashStage SHALL dispatch `ExecuteTurn` with `{instruction}\n\n{args}` and
/// publish `PromptSubmitted` carrying that exact text.
#[tokio::test]
async fn test_orchestrator_slash_stage_resolves_command_with_args() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());
    let composed = format!("{TEAM_INSTRUCTION}\n\nrefactor the parser");

    // -- Exec
    fixture
        .submit(Lane::Prompt, "/team refactor the parser")
        .await;

    // -- Check
    assert_eq!(
        fixture.take_turns(),
        vec![(composed.clone(), None, None)],
        "the composed text is the turn's prompt"
    );
    assert_eq!(
        fixture.take_prompt_rows(),
        vec![(composed, None)],
        "the intake row carries the same text as the turn"
    );
    assert!(
        fixture.state.worker_active,
        "a dispatched turn marks the worker active"
    );
    assert!(
        fixture.take_warnings().is_empty(),
        "a resolved command is not an unknown command"
    );
    Ok(())
}

/// WHEN a `task_id: None` submission names a registered command with no
/// arguments, THE SlashStage SHALL dispatch the instruction alone.
#[tokio::test]
async fn test_orchestrator_slash_stage_resolves_command_without_args() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());

    // -- Exec
    fixture.submit(Lane::Prompt, "/team").await;

    // -- Check
    assert_eq!(
        fixture.take_turns(),
        vec![(TEAM_INSTRUCTION.to_string(), None, None)],
        "a bare command composes the instruction alone"
    );
    assert_eq!(
        fixture.take_prompt_rows(),
        vec![(TEAM_INSTRUCTION.to_string(), None)]
    );
    Ok(())
}

/// WHEN a submission carries a `task_id`, THE SlashStage SHALL NOT resolve it,
/// whatever the text.
#[tokio::test]
async fn test_orchestrator_slash_stage_never_resolves_an_attributed_submission() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());

    // -- Exec
    fixture
        .submit_for_task("/team refactor the parser", "task-1")
        .await;

    // -- Check
    assert!(
        fixture.take_turns().is_empty(),
        "an attributed submission that names no host command runs no turn"
    );
    assert!(
        fixture.take_prompt_rows().is_empty(),
        "nothing was accepted, so no intake row is published"
    );
    assert_eq!(
        fixture.take_warnings(),
        vec!["Unknown slash command: /team refactor the parser".to_string()],
        "the submission is handled as the unknown command it is to the host"
    );
    Ok(())
}

/// WHEN a slash submission names neither a host command nor a registered command,
/// THE SlashStage SHALL publish the existing warning and dispatch nothing.
#[tokio::test]
async fn test_orchestrator_slash_stage_unknown_slash_keeps_the_warning() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());

    // -- Exec
    fixture.submit(Lane::Command, "/nope").await;

    // -- Check
    assert!(fixture.take_turns().is_empty());
    assert!(fixture.take_prompt_rows().is_empty());
    assert_eq!(
        fixture.take_warnings(),
        vec!["Unknown slash command: /nope".to_string()]
    );
    Ok(())
}

/// WHILE the session's plugins load, WHEN a submission names a command that is
/// not registered yet, THEN THE SlashStage SHALL refuse it with a reason naming
/// the pending load, and SHALL dispatch nothing.
#[tokio::test]
async fn test_orchestrator_slash_stage_unknown_slash_names_the_pending_load() -> Result<()> {
    // -- Setup & Fixtures: an empty registry, because the load has not landed.
    let mut fixture = Fixture::new(BTreeMap::new());
    fixture.state.plugin_gate = SubmitGate::pending();

    // -- Exec
    fixture.submit(Lane::Command, "/team refactor").await;

    // -- Check
    assert!(fixture.take_turns().is_empty());
    assert!(fixture.take_prompt_rows().is_empty());
    let warnings = fixture.take_warnings();
    assert_eq!(
        warnings.len(),
        1,
        "one refusal for one command: {warnings:?}"
    );
    assert!(
        warnings[0].contains("/team") && warnings[0].contains("still loading"),
        "the refusal must name the command and the pending load: {warnings:?}"
    );
    Ok(())
}

/// WHILE the session's plugins load, WHEN a prompt is submitted, THEN THE
/// SlashStage SHALL hold it: no turn runs against the catalog the load has not
/// filled yet.
#[tokio::test]
async fn test_orchestrator_slash_stage_prompt_waits_for_the_pending_load() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());
    fixture.state.plugin_gate = SubmitGate::pending();

    // -- Exec
    fixture.submit(Lane::Prompt, "hello").await;

    // -- Check
    assert!(
        fixture.take_turns().is_empty(),
        "a prompt submitted while the plugins load must dispatch no turn"
    );
    assert!(
        fixture.take_prompt_rows().is_empty(),
        "no intake row is published for a prompt the gate holds"
    );
    assert!(
        !fixture.state.worker_active,
        "a held prompt leaves the worker idle"
    );
    Ok(())
}

/// WHEN a host command is parsed, THE SlashStage SHALL route it as before: a
/// registry that holds a near-match never takes the host's command away.
#[tokio::test]
async fn test_orchestrator_slash_stage_host_command_routes_before_any_plugin_match() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());

    // -- Exec & Check
    fixture.submit(Lane::Command, "/help").await;
    assert_eq!(
        fixture.take_panels(),
        vec![SharedUiAction::Help],
        "the host's /help opens its panel"
    );
    assert!(fixture.take_turns().is_empty());

    // A registry entry differing only in case is a different command, and the
    // host's own `/help` stays the host's.
    let mut cased = Fixture::new(BTreeMap::from([(
        "Help".to_string(),
        PluginCommand {
            name: "Help".to_string(),
            description: "Coordinate the team".to_string(),
            instruction: TEAM_INSTRUCTION.to_string(),
            tools: Vec::new(),
        },
    )]));
    cased.submit(Lane::Command, "/help").await;
    assert_eq!(cased.take_panels(), vec![SharedUiAction::Help]);
    assert!(
        cased.take_turns().is_empty(),
        "only an exact match resolves, so /help stays the host command"
    );
    Ok(())
}

/// WHEN a resolved command arrives on the command lane, THE SlashStage SHALL
/// compose and dispatch it exactly as it does on the prompt lane: both lanes
/// reach one handler.
#[tokio::test]
async fn test_orchestrator_slash_stage_resolves_on_both_lanes() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = Fixture::new(team_registry());
    let expected = format!("{TEAM_INSTRUCTION}\n\ngo");

    // -- Exec
    fixture.submit(Lane::Command, "/team go").await;

    // -- Check
    assert_eq!(fixture.take_turns(), vec![(expected.clone(), None, None)]);
    assert_eq!(fixture.take_prompt_rows(), vec![(expected, None)]);
    Ok(())
}

// endregion: --- Tests
