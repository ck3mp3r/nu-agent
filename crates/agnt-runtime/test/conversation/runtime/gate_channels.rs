//! The gate a surface hosts: a turn whose call is `ask` reaches that surface.
//!
//! The runtime's resolver is the channel one when the surface handed its gate
//! ends over, so the card leaves on the surface's ask channel and the record the
//! surface settles is the answer the turn acts on.

// region:    --- Modules

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use agnt_kernel::{PermissionDecision as AnswerDecision, PermissionRecord};
use nu_protocol::Span;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::harness::*;
use super::*;
use crate::bus::RequestCancel;
use crate::conversation::turn::TurnEnd;
use crate::hook::GateChannels;
use crate::protocol::contracts::CoreRuntime;
use crate::tools::authz::PermissionsConfig;
use crate::tools::handler::McpToolRegistry;
use crate::types::ToolAnnotations;
use crate::utils::value_ext::extract_response_text_from_value;

// endregion: --- Modules

// region:    --- Fixtures

/// How long a test waits for the card the turn publishes.
const CARD_WAIT: Duration = Duration::from_secs(5);

/// The definition the model's tool call resolves against.
fn probe_tool_definition() -> Result<ToolDefinition> {
    Ok(ToolDefinition {
        annotations: ToolAnnotations::default(),
        name: ToolName::new("gate_probe")?,
        description: "Probes the gate.".to_string(),
        parameters: serde_json::json!({ "type": "object", "properties": {} }),
    })
}

/// A tool that answers a fixed value, so the turn's continuation proves the call
/// ran after the surface allowed it.
struct ProbeTool;

impl rig::tool::Tool for ProbeTool {
    const NAME: &'static str = "gate_probe";
    type Error = std::convert::Infallible;
    type Args = serde_json::Value;
    type Output = String;

    fn description(&self) -> String {
        "Probes the gate.".to_string()
    }

    fn parameters(&self) -> serde_json::Value {
        serde_json::json!({ "type": "object", "properties": {} })
    }

    async fn call(
        &self,
        _context: &mut rig::tool::ToolContext,
        _args: Self::Args,
    ) -> core::result::Result<Self::Output, Self::Error> {
        Ok("probe_ran".to_string())
    }
}

/// One call of the gate probe, then the answer the model answers with.
fn gate_model() -> MockCompletionModel {
    MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::tool_call("tc1", "gate_probe", serde_json::json!({})),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("allowed".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ])
}

/// Answer the first card the turn publishes, as a surface does: the ask names the
/// request, and the record that closes it names the same request.
async fn answer_once(
    asks: Receiver<PermissionRecord>,
    answers: Sender<PermissionRecord>,
) -> Result<PermissionRecord> {
    let record = tokio::time::timeout(CARD_WAIT, tokio::task::spawn_blocking(move || asks.recv()))
        .await
        .map_err(|_| "no card reached the surface")?
        .map_err(|err| format!("the ask thread failed: {err}"))?
        .map_err(|err| format!("the ask channel closed: {err}"))?;
    let PermissionRecord::Requested { request_id, .. } = &record else {
        return Err(format!("the surface is handed a card, not {record:?}").into());
    };
    answers.send(PermissionRecord::Decided {
        request_id: request_id.clone(),
        decision: AnswerDecision::AllowOnce,
        rule_identity: "global-ask".to_string(),
    })?;
    Ok(record)
}

/// The surface's ask end, readable more than once: the card arrives first and
/// the record that ends the ask after it.
type SurfaceAsks = Arc<StdMutex<Receiver<PermissionRecord>>>;

/// A runtime over the gate probe whose surface holds the gate's two ends:
/// `SurfaceAsks` is what the surface reads, and the returned sender is the end it
/// answers on — held so the ask stays answerable.
fn surface_fixture() -> Result<(RuntimeFixture, SurfaceAsks, Sender<PermissionRecord>)> {
    let mut fixture = make_runtime_with_mcp(
        gate_model(),
        McpToolRegistry::empty(),
        vec![probe_tool_definition()?],
    )?;
    fixture.runtime.tool_server_handle.add_tool(ProbeTool);
    let (ask_tx, ask_rx) = std::sync::mpsc::channel::<PermissionRecord>();
    let (answer_tx, answer_rx) = std::sync::mpsc::channel::<PermissionRecord>();
    fixture.runtime.gate_channels = Some(GateChannels::new(ask_tx, answer_rx));
    Ok((fixture, Arc::new(StdMutex::new(ask_rx)), answer_tx))
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a turn resolves a call whose policy is `Ask`, THEN the card SHALL be
/// published on the surface's ask channel, the record the surface settles SHALL
/// close the bus gate, and the call SHALL run.
#[tokio::test]
async fn execute_turn_gates_an_ask_through_the_surface_channels() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime_with_mcp(
        gate_model(),
        McpToolRegistry::empty(),
        vec![probe_tool_definition()?],
    )?;
    fixture.runtime.tool_server_handle.add_tool(ProbeTool);
    let (ask_tx, ask_rx) = std::sync::mpsc::channel::<PermissionRecord>();
    let (answer_tx, answer_rx) = std::sync::mpsc::channel::<PermissionRecord>();
    fixture.runtime.gate_channels = Some(GateChannels::new(ask_tx, answer_rx));
    let mut permission_rx = fixture.runtime.bus.dispositions().subscribe();

    // -- Exec
    let turn =
        fixture
            .runtime
            .execute_turn("probe the gate".to_string(), None, Span::test_data(), None);
    tokio::pin!(turn);
    let (end, answered) = tokio::join!(turn, answer_once(ask_rx, answer_tx));
    let card = answered?;

    // -- Check: the card named the gated call, and the settled record decided it.
    let PermissionRecord::Requested { ref call, .. } = card else {
        return Err(format!("the surface is handed a card, not {card:?}").into());
    };
    assert_eq!(
        call.name.0, "gate_probe",
        "the card must name the call it gates"
    );
    let records = drain_permissions(&mut permission_rx);
    assert!(
        records.iter().any(|record| matches!(
            record,
            PermissionRecord::Decided {
                decision: AnswerDecision::AllowOnce,
                ..
            }
        )),
        "the settled record must close the bus gate as allowed: {records:?}"
    );
    let TurnEnd::Completed { value } = end else {
        return Err(format!("an allowed call must complete the turn; got {end:?}").into());
    };
    assert_eq!(
        extract_response_text_from_value(&value),
        "allowed",
        "the turn must run on after the surface allowed the call"
    );
    Ok(())
}

/// WHEN the surface never answers and the decision deadline passes, THEN the
/// timeout record SHALL reach the surface's ask channel: the card it drew
/// collapses with the ask that ended.
#[tokio::test]
async fn execute_turn_publishes_the_timeout_on_the_surface_ask_channel() -> Result<()> {
    // -- Setup & Fixtures
    let (mut fixture, asks, _answers) = surface_fixture()?;
    fixture.runtime.permission_state.set_permissions(
        PermissionsConfig::safe_defaults(true)
            .with_decision_timeout(Some(Duration::from_millis(50))),
        "test permissions summary".to_string(),
    );

    // -- Exec
    let end = fixture
        .runtime
        .execute_turn("probe the gate".to_string(), None, Span::test_data(), None)
        .await;
    let card = next_surfaced(&asks).await?;
    let ended = next_surfaced(&asks).await?;

    // -- Check
    let PermissionRecord::Requested { request_id, .. } = &card else {
        return Err(format!("the surface is handed a card first, not {card:?}").into());
    };
    assert!(
        matches!(&ended, PermissionRecord::TimedOut { request_id: timed_out } if timed_out == request_id),
        "the timeout must reach the surface as the end of the ask it names: {ended:?}"
    );
    let TurnEnd::Completed { .. } = end else {
        return Err(format!("a timed-out ask must deny, not fail the turn; got {end:?}").into());
    };
    Ok(())
}

/// WHEN the turn is cancelled under an open ask, THEN the cancelled record SHALL
/// reach the surface's ask channel: the card goes with the ask it drew.
#[tokio::test]
async fn execute_turn_publishes_the_cancel_on_the_surface_ask_channel() -> Result<()> {
    // -- Setup & Fixtures
    let (mut fixture, asks, _answers) = surface_fixture()?;
    let cancel = fixture.runtime.bus.cancel().clone();

    // -- Exec
    let turn =
        fixture
            .runtime
            .execute_turn("probe the gate".to_string(), None, Span::test_data(), None);
    let (end, surfaced) = tokio::join!(turn, cancelled_once(asks, cancel));
    let (card, ended) = surfaced?;

    // -- Check
    let PermissionRecord::Requested { request_id, .. } = &card else {
        return Err(format!("the surface is handed a card first, not {card:?}").into());
    };
    assert!(
        matches!(&ended, PermissionRecord::Cancelled { request_id: cancelled, .. } if cancelled == request_id),
        "the cancel must reach the surface as the end of the ask it names: {ended:?}"
    );
    assert!(
        matches!(end, TurnEnd::Cancelled { .. }),
        "a cancelled turn reports the stop; got {end:?}"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The next record the surface is handed, or why none arrived in time.
async fn next_surfaced(asks: &SurfaceAsks) -> Result<PermissionRecord> {
    let asks = Arc::clone(asks);
    let record = tokio::time::timeout(
        CARD_WAIT,
        tokio::task::spawn_blocking(move || {
            let rx = asks
                .lock()
                .map_err(|err| format!("the ask lock was poisoned: {err}"))?;
            rx.recv()
                .map_err(|err| format!("the ask channel closed: {err}"))
        }),
    )
    .await
    .map_err(|_| "no record reached the surface")?
    .map_err(|err| format!("the ask thread failed: {err}"))??;
    Ok(record)
}

/// Answer the open ask by cancelling the turn, as a surface does: the card
/// arrives, the cancel is published, and the record that ends the ask follows.
async fn cancelled_once(
    asks: SurfaceAsks,
    cancel: crate::bus::CancelTx,
) -> Result<(PermissionRecord, PermissionRecord)> {
    let card = next_surfaced(&asks).await?;
    cancel
        .request_cancel()
        .await
        .map_err(|_| "the cancel must publish")?;
    let ended = next_surfaced(&asks).await?;
    Ok((card, ended))
}

/// Every gate record already queued on the dispositions subscriber.
fn drain_permissions(
    rx: &mut agnt_kernel::bus::StrictSubscription<PermissionRecord>,
) -> Vec<PermissionRecord> {
    let mut records = Vec::new();
    while let Ok(record) = rx.try_recv() {
        records.push(record);
    }
    records
}

// endregion: --- Test Support
