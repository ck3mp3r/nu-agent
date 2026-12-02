//! The session-class observer's identity: the persona and model a spine record's
//! dispatched event carries, read from the session's snapshot at that dispatch.
//!
//! The snapshot is the single identity source for both loops, so the spine no
//! longer writes one: a prompt's stamps and a switch's target are payload data,
//! and the context keeps what the snapshot holds when the event is delivered.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agnt_kernel::bus::{
    Dispositions, Lifecycle, LifecycleEvent as SessionEvent, SessionRecord, Stream,
};
use agnt_kernel::records::{
    PermissionRecord, PromptStamps, RequestId, ToolCall, ToolOutcome, ToolRecord, ToolSource,
    ToolStatus,
};
use serde_json::json;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use super::{ContextObservation, ContextProbe, OBSERVER_WAIT};
use crate::agent_context::AgentContext;
use crate::plugin::events::{LifecycleEvent, LifecycleHandlers};
use crate::plugin::observer::{ObserverStop, spawn_session};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN the session's snapshot holds persona `researcher` and a model and the
/// spine carries `TurnStarted` and `TurnCompleted`, THE session-class observer
/// SHALL deliver both contexts with that persona and model.
#[tokio::test]
async fn test_plugin_observer_turn_events_carry_the_snapshots_persona() -> Result<()> {
    // -- Setup & Fixtures
    let snapshot = AgentContext::default().with_persona(Some("researcher".to_string()));
    snapshot.set_model("provider/model".to_string());
    let fixture = SessionFixture::new(snapshot);

    // -- Exec
    fixture.spine(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    fixture.spine(SessionEvent::TurnCompleted {
        task_id: None,
        duration_ms: 1500,
    })?;
    let observations = fixture.drain().await?;

    // -- Check
    let started = observations
        .first()
        .ok_or("the turn-started handler must have been delivered")?;
    assert_eq!(started.event, LifecycleEvent::TurnStarted);
    assert_eq!(started.agent, Some("researcher".to_string()));
    assert_eq!(started.model, Some("provider/model".to_string()));
    let completed = observations
        .get(1)
        .ok_or("the turn-completed handler must have been delivered")?;
    assert_eq!(completed.event, LifecycleEvent::TurnCompleted);
    assert_eq!(completed.agent, Some("researcher".to_string()));
    assert_eq!(completed.model, Some("provider/model".to_string()));
    Ok(())
}

/// WHEN the snapshot's persona changes between two spine records, THE
/// session-class observer SHALL deliver the later record with the persona the
/// snapshot holds at that dispatch: the identity is read per dispatch, not once
/// when the loop is spawned.
#[tokio::test]
async fn test_plugin_observer_turn_events_carry_the_persona_set_between_records() -> Result<()> {
    // -- Setup & Fixtures
    let snapshot = AgentContext::default().with_persona(Some("researcher".to_string()));
    let fixture = SessionFixture::new(snapshot);

    // -- Exec
    fixture.spine(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    // Wait for the first record to land, so the switch below is never the
    // identity the started record carries.
    tokio::time::timeout(OBSERVER_WAIT, fixture.delivered.notified()).await?;
    fixture.snapshot.set_persona(Some("reviewer".to_string()));
    fixture.spine(SessionEvent::TurnCompleted {
        task_id: None,
        duration_ms: 1500,
    })?;
    let observations = fixture.drain().await?;

    // -- Check
    let started = observations
        .first()
        .ok_or("the turn-started handler must have been delivered")?;
    assert_eq!(started.event, LifecycleEvent::TurnStarted);
    assert_eq!(started.agent, Some("researcher".to_string()));
    let completed = observations
        .get(1)
        .ok_or("the turn-completed handler must have been delivered")?;
    assert_eq!(completed.event, LifecycleEvent::TurnCompleted);
    assert_eq!(
        completed.agent,
        Some("reviewer".to_string()),
        "the later record must carry the identity the snapshot holds at its dispatch"
    );
    Ok(())
}

/// WHEN the session carries the window `TurnStarted` → stream tool records → a
/// timed-out permission → `TurnCompleted` while the snapshot holds persona
/// `researcher` and a model, THE session-class observer SHALL deliver EVERY
/// context in that window with that persona and model — the in-flight records
/// included, not only the turn's ends.
#[tokio::test]
async fn test_plugin_observer_turn_records_carry_the_persona_in_flight() -> Result<()> {
    // -- Setup & Fixtures
    let snapshot = AgentContext::default().with_persona(Some("researcher".to_string()));
    snapshot.set_model("provider/model".to_string());
    let fixture = SessionFixture::new(snapshot);
    let call = ToolCall::new("nu", ToolSource::Builtin, r#"{"script":"ls"}"#);

    // -- Exec
    fixture.spine(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    fixture.stream(SessionRecord::Tool(ToolRecord::Started {
        call: call.clone(),
    }))?;
    fixture.stream(SessionRecord::Tool(ToolRecord::Completed {
        call,
        outcome: ToolOutcome {
            status: ToolStatus::Success,
            text: "a.txt".to_string(),
            message: None,
            kind: None,
        },
    }))?;
    fixture.permission(PermissionRecord::TimedOut {
        request_id: RequestId::mint(),
    })?;
    fixture.spine(SessionEvent::TurnCompleted {
        task_id: None,
        duration_ms: 1500,
    })?;
    let observations = fixture.drain().await?;

    // -- Check
    let events = observations
        .iter()
        .map(|observation| observation.event)
        .collect::<Vec<_>>();
    assert_eq!(
        events,
        vec![
            LifecycleEvent::TurnStarted,
            LifecycleEvent::ToolStarted,
            LifecycleEvent::ToolCompleted,
            LifecycleEvent::PermissionDecisionTimedOut,
            LifecycleEvent::TurnCompleted,
        ],
        "the window must reach its handler in the order the session published it"
    );
    for observation in &observations {
        assert_eq!(
            observation.agent.as_deref(),
            Some("researcher"),
            "{:?} must carry the snapshot's persona",
            observation.event
        );
        assert_eq!(
            observation.model.as_deref(),
            Some("provider/model"),
            "{:?} must carry the snapshot's model",
            observation.event
        );
    }
    Ok(())
}

/// WHEN a spine `PromptSubmitted` names `agent = Some("other")` and a model of its
/// own, THEN THE prompt record SHALL dispatch no event, AND every event around it
/// SHALL carry the snapshot's identity, AND the switch payloads SHALL stay
/// `{"from": ..., "to": ...}`.
#[tokio::test]
async fn test_plugin_observer_turn_events_ignore_the_prompt_stamps_identity() -> Result<()> {
    // -- Setup & Fixtures
    let snapshot = AgentContext::default().with_persona(Some("researcher".to_string()));
    snapshot.set_model("provider/model".to_string());
    let fixture = SessionFixture::new(snapshot);

    // -- Exec
    fixture.spine(SessionEvent::PromptSubmitted {
        text: "remember the milk".to_string(),
        task_id: None,
        stamps: PromptStamps {
            model: Some("other-model".to_string()),
            agent: Some("other".to_string()),
            ..PromptStamps::default()
        },
    })?;
    fixture.spine(SessionEvent::TurnStarted {
        prompt: "remember the milk".to_string(),
        task_id: None,
    })?;
    fixture.spine(SessionEvent::AgentSwitched {
        from: Some("researcher".to_string()),
        to: "reviewer".to_string(),
    })?;
    fixture.spine(SessionEvent::ModelSwitched {
        from: "provider/model".to_string(),
        to: "provider/light".to_string(),
    })?;
    let observations = fixture.drain().await?;

    // -- Check
    let started = observations
        .first()
        .ok_or("the turn-started handler must have been delivered")?;
    assert_eq!(
        started.event,
        LifecycleEvent::TurnStarted,
        "the submitted prompt must dispatch no event of its own"
    );
    assert_eq!(started.agent, Some("researcher".to_string()));
    assert_eq!(started.model, Some("provider/model".to_string()));
    let switched = observations
        .get(1)
        .ok_or("the agent-switched handler must have been delivered")?;
    assert_eq!(switched.event, LifecycleEvent::AgentSwitched);
    assert_eq!(
        switched.payload,
        json!({ "from": "researcher", "to": "reviewer" })
    );
    assert_eq!(
        switched.agent,
        Some("researcher".to_string()),
        "the switch record must not rewrite the identity the snapshot holds"
    );
    let model_switched = observations
        .get(2)
        .ok_or("the model-switched handler must have been delivered")?;
    assert_eq!(model_switched.event, LifecycleEvent::ModelSwitched);
    assert_eq!(
        model_switched.payload,
        json!({ "from": "provider/model", "to": "provider/light" })
    );
    assert_eq!(model_switched.model, Some("provider/model".to_string()));
    Ok(())
}

/// WHILE the session's snapshot holds no persona and no model, THE session-class
/// observer SHALL deliver turn events with `agent = None` and `model = None`.
#[tokio::test]
async fn test_plugin_observer_turn_events_stay_absent_without_a_persona() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = SessionFixture::new(AgentContext::default());

    // -- Exec
    fixture.spine(SessionEvent::TurnStarted {
        prompt: "list the files".to_string(),
        task_id: None,
    })?;
    let observations = fixture.drain().await?;

    // -- Check
    let started = observations
        .first()
        .ok_or("the turn-started handler must have been delivered")?;
    assert_eq!(started.event, LifecycleEvent::TurnStarted);
    assert_eq!(started.agent, None);
    assert_eq!(started.model, None);
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A running session-class observer and the records its probe made.
///
/// The fixture owns both rings, so dropping it closes them: the observer delivers
/// everything queued and ends, and the test reads one complete run in order.
/// `snapshot` is the session's own handle, so a test can change the identity the
/// loop reads; `delivered` is the midpoint a test waits on when it acts between
/// two records.
struct SessionFixture {
    stream: Stream,
    dispositions: Dispositions,
    lifecycle: Lifecycle,
    records: Arc<Mutex<Vec<ContextObservation>>>,
    /// The session's snapshot, shared with the running loop.
    snapshot: AgentContext,
    /// Signalled once per dispatch, so a test can act between two records.
    delivered: Arc<Notify>,
    task: JoinHandle<()>,
}

impl SessionFixture {
    /// Spawn the observer over fresh rings, with `snapshot` as the session's
    /// snapshot and one probe on every event below.
    fn new(snapshot: AgentContext) -> Self {
        let stream = Stream::new();
        let dispositions = Dispositions::new();
        let lifecycle = Lifecycle::new();
        let records = Arc::new(Mutex::new(Vec::new()));
        let delivered = Arc::new(Notify::new());
        let handlers = LifecycleHandlers::new(
            [
                LifecycleEvent::TurnStarted,
                LifecycleEvent::TurnCompleted,
                LifecycleEvent::ToolStarted,
                LifecycleEvent::ToolCompleted,
                LifecycleEvent::PermissionDecisionTimedOut,
                LifecycleEvent::AgentSwitched,
                LifecycleEvent::ModelSwitched,
            ]
            .map(|event| {
                (
                    event,
                    ContextProbe {
                        records: Arc::clone(&records),
                        delivered: Some(Arc::clone(&delivered)),
                    },
                )
            }),
        );
        let task = spawn_session(
            &stream,
            &dispositions,
            &lifecycle,
            handlers,
            PathBuf::from("/work"),
            snapshot.clone(),
            ObserverStop::default(),
        );
        Self {
            stream,
            dispositions,
            lifecycle,
            records,
            snapshot,
            delivered,
            task,
        }
    }

    /// Publish one spine record.
    fn spine(&self, event: SessionEvent) -> Result<()> {
        self.lifecycle.publish(event)?;
        Ok(())
    }

    /// Publish one stream record.
    fn stream(&self, record: SessionRecord) -> Result<()> {
        self.stream.publish(record)?;
        Ok(())
    }

    /// Publish one gate record on the dispositions lane.
    fn permission(&self, record: PermissionRecord) -> Result<()> {
        self.dispositions.publish(record)?;
        Ok(())
    }

    /// Close the spine, wait for the observer to deliver everything it queued, and
    /// answer the records.
    ///
    /// The stream stays open until the observer has ended: a turn's end drains the
    /// stream for its fold, and a ring closed under it would look like a stream
    /// that ended rather than one with nothing queued.
    async fn drain(self) -> Result<Vec<ContextObservation>> {
        let Self {
            stream,
            lifecycle,
            records,
            mut task,
            ..
        } = self;
        drop(lifecycle);
        tokio::time::timeout(OBSERVER_WAIT, &mut task).await??;
        drop(stream);
        task.abort();
        let observations = records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone();
        Ok(observations)
    }
}

// endregion: --- Test Support
