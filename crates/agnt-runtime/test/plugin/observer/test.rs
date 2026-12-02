//! The observer loop's delivery order: a turn's end reads the fold its own stream
//! records made, never a fold one record behind.
//!
//! The test drives the interleaving the executor produces: the turn's last stream
//! records and its end on the spine both publish while an earlier handler is still
//! running. The agent-class cases drive the other loop: the identity an agent
//! record carries is the snapshot's, read at the dispatch that delivers it. The
//! session-class cases assert the same identity on the spine: the snapshot is the
//! single identity source for both loops.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agnt_kernel::bus::{
    AgentEvent, AgentTx, Dispositions, Lifecycle, LifecycleEvent as SessionEvent, SessionRecord,
    Stream,
};
use agnt_kernel::records::{InferenceRecord, ToolCall, ToolRecord, ToolSource, TurnRecord, Usage};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::agent_context::AgentContext;
use crate::plugin::events::{
    LifecycleContext, LifecycleError, LifecycleEvent, LifecycleHandler, LifecycleHandlers,
};
use crate::plugin::observer::{ObserverStop, spawn_agent, spawn_session};

mod session;

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// How long a test waits for the observer task to reach the point it asserts.
const OBSERVER_WAIT: Duration = Duration::from_secs(5);

// region:    --- Test doubles

/// A handler that gates the turn's start and records the turn's end.
///
/// The gate holds the observer inside one dispatch while the test publishes the
/// turn's last records; the recorder keeps the payload the end carried.
struct ObserverProbe {
    entered: Arc<Notify>,
    release: Arc<Notify>,
    records: Arc<Mutex<Vec<Value>>>,
    delivered: Arc<Notify>,
}

impl LifecycleHandler for ObserverProbe {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> core::result::Result<(), LifecycleError> {
        // The turn's start is the dispatch that runs while the turn's own records
        // publish, so it holds until the test releases it.
        if event == LifecycleEvent::TurnStarted {
            self.entered.notify_one();
            self.release.notified().await;
            return Ok(());
        }
        self.records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(context.payload.clone());
        self.delivered.notify_one();
        Ok(())
    }
}

/// A handler that records what each dispatch carried.
///
/// The record keeps the identity the context carried beside the event and its
/// payload, so a test asserts the whole dispatch rather than the payload alone.
/// `delivered` is the midpoint a test waits on when it acts between two records;
/// a test that drains one whole run leaves it `None`.
#[derive(Clone)]
struct ContextProbe {
    records: Arc<Mutex<Vec<ContextObservation>>>,
    delivered: Option<Arc<Notify>>,
}

impl LifecycleHandler for ContextProbe {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> core::result::Result<(), LifecycleError> {
        self.records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(ContextObservation {
                event,
                agent: context.agent.clone(),
                model: context.model.clone(),
                payload: context.payload.clone(),
            });
        if let Some(delivered) = &self.delivered {
            delivered.notify_one();
        }
        Ok(())
    }
}

/// One dispatch, as the handler saw it.
#[derive(Clone)]
struct ContextObservation {
    event: LifecycleEvent,
    agent: Option<String>,
    model: Option<String>,
    payload: Value,
}

// endregion: --- Test doubles

// region:    --- Tests

/// WHEN a turn's stream records and its spine end are both queued while a handler
/// is still running, THE `on_turn_completed` payload SHALL carry the totals those
/// stream records make, and SHALL NOT carry a record queued behind the turn's own
/// end: the turn's end folds exactly what it published, and no more.
#[tokio::test]
async fn test_plugin_observer_turn_payload_includes_records_queued_at_the_turns_end() -> Result<()>
{
    // -- Setup & Fixtures
    let stream = Stream::new();
    let lifecycle = Lifecycle::new();
    let dispositions = Dispositions::new();
    let entered = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let records = Arc::new(Mutex::new(Vec::new()));
    let delivered = Arc::new(Notify::new());
    let handlers = LifecycleHandlers::new([
        (
            LifecycleEvent::TurnStarted,
            ObserverProbe {
                entered: Arc::clone(&entered),
                release: Arc::clone(&release),
                records: Arc::clone(&records),
                delivered: Arc::clone(&delivered),
            },
        ),
        (
            LifecycleEvent::TurnCompleted,
            ObserverProbe {
                entered: Arc::clone(&entered),
                release: Arc::clone(&release),
                records: Arc::clone(&records),
                delivered: Arc::clone(&delivered),
            },
        ),
    ]);
    let task = spawn_session(
        &stream,
        &dispositions,
        &lifecycle,
        handlers,
        PathBuf::from("/work"),
        AgentContext::default(),
        ObserverStop::default(),
    );
    let call = ToolCall::new("nu", ToolSource::Builtin, r#"{"script":"ls"}"#);

    // -- Exec
    lifecycle.publish(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    // The observer is inside the turn-start dispatch now: nothing below is read
    // until the test releases it.
    tokio::time::timeout(OBSERVER_WAIT, entered.notified()).await?;

    // The turn's records publish in the executor's order: its last stream records,
    // then its end on the spine.
    stream.publish(SessionRecord::Tool(ToolRecord::Started {
        call: call.clone(),
    }))?;
    stream.publish(SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 11,
            output_tokens: 5,
            total_tokens: Some(16),
            cost: Some(0.0025),
            cost_complete: true,
        },
    }))?;
    stream.publish(SessionRecord::Turn(TurnRecord::Completed {
        duration_ms: 1500,
    }))?;
    // A record another producer queues behind the turn's own end belongs to no
    // part of this turn, so the drain stops at the end it published.
    stream.publish(SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 99,
            output_tokens: 99,
            total_tokens: Some(198),
            cost: Some(9.0),
            cost_complete: true,
        },
    }))?;
    lifecycle.publish(SessionEvent::TurnCompleted {
        task_id: None,
        duration_ms: 1500,
    })?;
    release.notify_one();
    tokio::time::timeout(OBSERVER_WAIT, delivered.notified()).await?;

    // -- Check
    let payload = records
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .first()
        .ok_or("the turn-completed handler must have been delivered")?
        .clone();
    assert_eq!(payload["tool_calls"], json!(1));
    assert_eq!(payload["input_tokens"], json!(11));
    assert_eq!(payload["output_tokens"], json!(5));
    assert_eq!(payload["total_tokens"], json!(16));
    assert_eq!(payload["cost"], json!(0.0025));
    assert_eq!(payload["cost_complete"], json!(true));
    assert_eq!(payload["duration_ms"], json!(1500));
    task.abort();
    Ok(())
}

/// WHEN the observer holds beats queued behind a running handler and the host sets
/// the stop flag, THE observer SHALL deliver those beats and end on its own,
/// without waiting for the session's channels to close.
#[tokio::test]
async fn test_plugin_observer_session_stop_delivers_the_queued_beats_then_ends() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let lifecycle = Lifecycle::new();
    let entered = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let records = Arc::new(Mutex::new(Vec::new()));
    let delivered = Arc::new(Notify::new());
    let probe = || ObserverProbe {
        entered: Arc::clone(&entered),
        release: Arc::clone(&release),
        records: Arc::clone(&records),
        delivered: Arc::clone(&delivered),
    };
    let handlers = LifecycleHandlers::new([
        (LifecycleEvent::TurnStarted, probe()),
        (LifecycleEvent::TurnCompleted, probe()),
        (LifecycleEvent::ToolStarted, probe()),
    ]);
    let stop = ObserverStop::default();
    let dispositions = Dispositions::new();
    let task = spawn_session(
        &stream,
        &dispositions,
        &lifecycle,
        handlers,
        PathBuf::from("/work"),
        AgentContext::default(),
        stop.clone(),
    );
    let call = ToolCall::new("nu", ToolSource::Builtin, r#"{"script":"ls"}"#);

    // -- Exec
    lifecycle.publish(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    // The observer is inside the turn-start dispatch, so the beats published
    // below are still queued when the flag is set.
    tokio::time::timeout(OBSERVER_WAIT, entered.notified()).await?;
    stream.publish(SessionRecord::Tool(ToolRecord::Started { call }))?;
    lifecycle.publish(SessionEvent::TurnCompleted {
        task_id: None,
        duration_ms: 1500,
    })?;
    stop.request();
    release.notify_one();
    // Nothing closes the rings here: the observer ends because it was asked to.
    tokio::time::timeout(OBSERVER_WAIT, task).await??;

    // -- Check
    let payloads = records
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    assert_eq!(
        payloads.len(),
        2,
        "the tool beat and the turn's end must both land before the task ends"
    );
    assert_eq!(payloads[1]["duration_ms"], json!(1500));
    Ok(())
}

/// WHEN no stop is requested, THE observer SHALL still end when the session's
/// channels close, and SHALL deliver the beats queued before the close.
#[tokio::test]
async fn test_plugin_observer_session_ends_when_the_channels_close() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let lifecycle = Lifecycle::new();
    let records = Arc::new(Mutex::new(Vec::new()));
    let handlers = LifecycleHandlers::new([(
        LifecycleEvent::TurnStarted,
        ContextProbe {
            records: Arc::clone(&records),
            delivered: None,
        },
    )]);
    let dispositions = Dispositions::new();
    let task = spawn_session(
        &stream,
        &dispositions,
        &lifecycle,
        handlers,
        PathBuf::from("/work"),
        AgentContext::default(),
        ObserverStop::default(),
    );

    // -- Exec
    lifecycle.publish(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    drop(lifecycle);
    tokio::time::timeout(OBSERVER_WAIT, task).await??;

    // -- Check
    let delivered = records
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .len();
    assert_eq!(
        delivered, 1,
        "the beat queued before the close must land before the task ends"
    );
    Ok(())
}

/// WHEN the agent-class observer delivers `Started` while the session's snapshot
/// holds persona `researcher` and a model, THE `on_agent_started` context SHALL
/// carry that persona and model, and the payload SHALL stay `{"mode": ...}`.
#[tokio::test]
async fn test_plugin_observer_agent_started_marks_the_snapshots_persona() -> Result<()> {
    // -- Setup & Fixtures
    let snapshot = AgentContext::default().with_persona(Some("researcher".to_string()));
    snapshot.set_model("provider/model".to_string());
    let fixture = AgentFixture::new(snapshot);

    // -- Exec
    fixture
        .send(AgentEvent::Started {
            mode: "tui".to_string(),
        })
        .await?;
    let observations = fixture.drain().await?;

    // -- Check
    let observation = observations
        .first()
        .ok_or("the agent-started handler must have been delivered")?;
    assert_eq!(observation.event, LifecycleEvent::AgentStarted);
    assert_eq!(observation.agent, Some("researcher".to_string()));
    assert_eq!(observation.model, Some("provider/model".to_string()));
    assert_eq!(observation.payload, json!({ "mode": "tui" }));
    Ok(())
}

/// WHILE the session's snapshot holds no persona and no model, THE
/// `on_agent_started` context SHALL carry `agent = None` and `model = None`.
#[tokio::test]
async fn test_plugin_observer_agent_started_stays_absent_without_a_persona() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = AgentFixture::new(AgentContext::default());

    // -- Exec
    fixture
        .send(AgentEvent::Started {
            mode: "tui".to_string(),
        })
        .await?;
    let observations = fixture.drain().await?;

    // -- Check
    let observation = observations
        .first()
        .ok_or("the agent-started handler must have been delivered")?;
    assert_eq!(observation.event, LifecycleEvent::AgentStarted);
    assert_eq!(observation.agent, None);
    assert_eq!(observation.model, None);
    Ok(())
}

/// WHEN the snapshot's persona changes between two agent-class records, THE
/// observer SHALL deliver the later record with the persona the snapshot holds
/// then: `on_agent_stopped` names the persona the session ended on.
#[tokio::test]
async fn test_plugin_observer_agent_records_carry_the_current_snapshot_identity() -> Result<()> {
    // -- Setup & Fixtures
    let snapshot = AgentContext::default().with_persona(Some("a".to_string()));
    let fixture = AgentFixture::new(snapshot.clone());

    // -- Exec
    fixture
        .send(AgentEvent::Started {
            mode: "tui".to_string(),
        })
        .await?;
    // Wait for the first record to land, so the switch below is never the
    // identity the started record carries.
    tokio::time::timeout(OBSERVER_WAIT, fixture.delivered.notified()).await?;
    snapshot.set_persona(Some("b".to_string()));
    fixture
        .send(AgentEvent::Shutdown {
            reason: "completed".to_string(),
        })
        .await?;
    let observations = fixture.drain().await?;

    // -- Check
    let started = observations
        .first()
        .ok_or("the agent-started handler must have been delivered")?;
    assert_eq!(started.agent, Some("a".to_string()));
    let stopped = observations
        .get(1)
        .ok_or("the agent-stopped handler must have been delivered")?;
    assert_eq!(stopped.event, LifecycleEvent::AgentStopped);
    assert_eq!(stopped.agent, Some("b".to_string()));
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A running agent-class observer and the records its probe made.
struct AgentFixture {
    /// The process-wide channel this fixture owns; dropping it closes the ring.
    agent_tx: AgentTx,
    records: Arc<Mutex<Vec<ContextObservation>>>,
    /// Signalled once per dispatch, so a test can act between two records.
    delivered: Arc<Notify>,
    task: JoinHandle<()>,
}

impl AgentFixture {
    /// Spawn the observer over a fresh channel, with `snapshot` as the session's
    /// snapshot and one probe on both agent-class events.
    fn new(snapshot: AgentContext) -> Self {
        let agent_tx = AgentTx::new("agent", 16);
        let records = Arc::new(Mutex::new(Vec::new()));
        let delivered = Arc::new(Notify::new());
        let handlers = LifecycleHandlers::new([
            (
                LifecycleEvent::AgentStarted,
                ContextProbe {
                    records: Arc::clone(&records),
                    delivered: Some(Arc::clone(&delivered)),
                },
            ),
            (
                LifecycleEvent::AgentStopped,
                ContextProbe {
                    records: Arc::clone(&records),
                    delivered: Some(Arc::clone(&delivered)),
                },
            ),
        ]);
        let task = spawn_agent(&agent_tx, handlers, PathBuf::from("/work"), snapshot);
        Self {
            agent_tx,
            records,
            delivered,
            task,
        }
    }

    /// Publish one agent-class record.
    async fn send(&self, event: AgentEvent) -> Result<()> {
        self.agent_tx.send(event).await?;
        Ok(())
    }

    /// Close the ring, wait for the observer to deliver everything queued, and
    /// answer the records.
    async fn drain(mut self) -> Result<Vec<ContextObservation>> {
        drop(self.agent_tx);
        tokio::time::timeout(OBSERVER_WAIT, &mut self.task).await??;
        self.task.abort();
        let observations = self
            .records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        Ok(observations)
    }
}

// endregion: --- Test Support
