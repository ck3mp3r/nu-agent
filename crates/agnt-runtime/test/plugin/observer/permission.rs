//! The gate records a plugin observer delivers: a live beat rides the strict
//! dispositions lane, and a gate record on the session stream is replayed
//! history that names no live beat.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agnt_kernel::bus::{Dispositions, Lifecycle, SessionRecord, Stream};
use agnt_kernel::records::{
    AutoResolution, PermissionDecision, PermissionRecord, RequestId, ToolCall, ToolSource,
};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use crate::agent_context::AgentContext;
use crate::plugin::events::{
    LifecycleContext, LifecycleError, LifecycleEvent, LifecycleHandler, LifecycleHandlers,
};
use crate::plugin::observer::{ObserverStop, spawn_session};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// How long a test waits for the observer task to end.
const OBSERVER_WAIT: Duration = Duration::from_secs(5);

// region:    --- Test doubles

/// A handler that records every gate beat it is handed, with the payload.
struct GateProbe {
    records: Arc<Mutex<Vec<(LifecycleEvent, Value)>>>,
}

impl LifecycleHandler for GateProbe {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> core::result::Result<(), LifecycleError> {
        self.records
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push((event, context.payload.clone()));
        Ok(())
    }
}

/// The session-class observer over fresh rings, with one probe on every gate
/// beat it can deliver.
struct PermissionFixture {
    stream: Stream,
    dispositions: Dispositions,
    lifecycle: Lifecycle,
    records: Arc<Mutex<Vec<(LifecycleEvent, Value)>>>,
    task: JoinHandle<()>,
}

impl PermissionFixture {
    /// Spawn the observer over fresh rings, with `snapshot` as the session's.
    fn new(snapshot: AgentContext) -> Self {
        let stream = Stream::new();
        let dispositions = Dispositions::new();
        let lifecycle = Lifecycle::new();
        let records = Arc::new(Mutex::new(Vec::new()));
        let handlers = LifecycleHandlers::new(
            [
                LifecycleEvent::PermissionRequested,
                LifecycleEvent::PermissionDecisionSubmitted,
                LifecycleEvent::PermissionDecisionTimedOut,
                LifecycleEvent::PermissionDecisionIgnored,
                LifecycleEvent::PermissionRequestCancelled,
                LifecycleEvent::PermissionAutoResolved,
            ]
            .map(|event| {
                (
                    event,
                    GateProbe {
                        records: Arc::clone(&records),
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
            snapshot,
            ObserverStop::default(),
        );
        Self {
            stream,
            dispositions,
            lifecycle,
            records,
            task,
        }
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

    /// Close the spine, wait for the observer to end, and answer what it
    /// delivered.
    async fn drain(self) -> Result<Vec<(LifecycleEvent, Value)>> {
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

/// The gate ask the cases publish, and its request id.
fn requested() -> (PermissionRecord, RequestId) {
    let request_id = RequestId::mint();
    let call = ToolCall::new(
        "write_diagram",
        ToolSource::Unknown,
        r#"{"content":"graph"}"#,
    );
    let record = PermissionRecord::Requested {
        request_id: request_id.clone(),
        call,
        mode: None,
        rule_identity: "tool:write_diagram".to_string(),
        scope: "tool".to_string(),
        target_field: None,
        pattern: "*".to_string(),
        summary: String::new(),
        shows_preview: true,
        preview: Some("graph".to_string()),
    };
    (record, request_id)
}

// endregion: --- Test doubles

// region:    --- Tests

/// WHEN a gate record replays on the session stream, THE session-class observer
/// SHALL deliver no lifecycle event for it: the stream carries replayed history,
/// and only the dispositions lane carries a live gate beat.
#[tokio::test]
async fn test_plugin_observer_replayed_gate_record_fires_no_event() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = PermissionFixture::new(AgentContext::default());
    let (request, _) = requested();

    // -- Exec
    fixture.stream(SessionRecord::Permission(request))?;
    let observations = fixture.drain().await?;

    // -- Check
    assert!(
        observations.is_empty(),
        "a replayed gate record is history, not a beat: {observations:?}"
    );
    Ok(())
}

/// WHEN the same gate ask publishes on the dispositions lane, THE session-class
/// observer SHALL deliver exactly one `PermissionRequested` carrying its request
/// id.
#[tokio::test]
async fn test_plugin_observer_disposition_gate_record_fires_its_event() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = PermissionFixture::new(AgentContext::default());
    let (request, request_id) = requested();

    // -- Exec
    fixture.permission(request)?;
    let observations = fixture.drain().await?;

    // -- Check
    assert_eq!(
        observations.len(),
        1,
        "the live lane delivers one beat: {observations:?}"
    );
    let (event, payload) = observations
        .first()
        .ok_or("the beat must reach its handler")?;
    assert_eq!(*event, LifecycleEvent::PermissionRequested);
    assert_eq!(
        payload["request_id"],
        json!(request_id.as_str()),
        "the payload must carry the record's own request id"
    );
    Ok(())
}

/// WHEN a decision publishes on the dispositions lane, THE session-class observer
/// SHALL deliver exactly one `PermissionDecisionSubmitted` carrying the record's
/// request id and the decision's wire name.
#[tokio::test]
async fn test_plugin_observer_decided_gate_record_fires_its_event() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = PermissionFixture::new(AgentContext::default());
    let request_id = RequestId::mint();
    let record = PermissionRecord::Decided {
        request_id: request_id.clone(),
        decision: PermissionDecision::AllowOnce,
        rule_identity: "tool:write_diagram".to_string(),
    };

    // -- Exec
    fixture.permission(record)?;
    let observations = fixture.drain().await?;

    // -- Check
    assert_eq!(
        observations.len(),
        1,
        "the live lane delivers one beat: {observations:?}"
    );
    let (event, payload) = observations
        .first()
        .ok_or("the beat must reach its handler")?;
    assert_eq!(*event, LifecycleEvent::PermissionDecisionSubmitted);
    assert_eq!(
        payload["request_id"],
        json!(request_id.as_str()),
        "the payload must carry the record's own request id"
    );
    assert_eq!(
        payload["decision"],
        json!("allow_once"),
        "the payload must carry the decision's wire name"
    );
    assert_eq!(
        payload["matched_rule_identity"],
        json!("tool:write_diagram"),
        "the payload must carry the rule the decision recorded"
    );
    Ok(())
}

/// WHEN a submitted decision is discarded, THE session-class observer SHALL
/// deliver exactly one `PermissionDecisionIgnored` carrying the record's request
/// id and the reason it carried.
#[tokio::test]
async fn test_plugin_observer_ignored_gate_record_fires_its_event() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = PermissionFixture::new(AgentContext::default());
    let request_id = RequestId::mint();
    let record = PermissionRecord::Ignored {
        request_id: request_id.clone(),
        reason: "stale decision".to_string(),
    };

    // -- Exec
    fixture.permission(record)?;
    let observations = fixture.drain().await?;

    // -- Check
    assert_eq!(
        observations.len(),
        1,
        "the live lane delivers one beat: {observations:?}"
    );
    let (event, payload) = observations
        .first()
        .ok_or("the beat must reach its handler")?;
    assert_eq!(*event, LifecycleEvent::PermissionDecisionIgnored);
    assert_eq!(
        payload["request_id"],
        json!(request_id.as_str()),
        "the payload must carry the record's own request id"
    );
    assert_eq!(
        payload["reason"],
        json!("stale decision"),
        "the payload must carry the reason the record named"
    );
    Ok(())
}

/// WHEN a request is abandoned because its turn was cancelled, THE session-class
/// observer SHALL deliver exactly one `PermissionRequestCancelled` carrying the
/// record's request id and the rule it matched.
#[tokio::test]
async fn test_plugin_observer_cancelled_gate_record_fires_its_event() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = PermissionFixture::new(AgentContext::default());
    let request_id = RequestId::mint();
    let record = PermissionRecord::Cancelled {
        request_id: request_id.clone(),
        rule_identity: "tool:write_diagram".to_string(),
    };

    // -- Exec
    fixture.permission(record)?;
    let observations = fixture.drain().await?;

    // -- Check
    assert_eq!(
        observations.len(),
        1,
        "the live lane delivers one beat: {observations:?}"
    );
    let (event, payload) = observations
        .first()
        .ok_or("the beat must reach its handler")?;
    assert_eq!(*event, LifecycleEvent::PermissionRequestCancelled);
    assert_eq!(
        payload["request_id"],
        json!(request_id.as_str()),
        "the payload must carry the record's own request id"
    );
    assert_eq!(
        payload["matched_rule_identity"],
        json!("tool:write_diagram"),
        "the payload must carry the rule the request matched"
    );
    Ok(())
}

/// WHEN a policy resolves a call without prompting, THE session-class observer
/// SHALL deliver exactly one `PermissionAutoResolved` carrying the resolution's
/// wire name and no request id: the variant names none.
#[tokio::test]
async fn test_plugin_observer_auto_resolved_gate_record_fires_its_event() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = PermissionFixture::new(AgentContext::default());
    let record = PermissionRecord::AutoResolved {
        rule_identity: "tool:write_diagram".to_string(),
        action: AutoResolution::Allow,
        reason: Some("allow rule".to_string()),
        call_id: None,
        shows_preview: false,
        preview: None,
    };

    // -- Exec
    fixture.permission(record)?;
    let observations = fixture.drain().await?;

    // -- Check
    assert_eq!(
        observations.len(),
        1,
        "the live lane delivers one beat: {observations:?}"
    );
    let (event, payload) = observations
        .first()
        .ok_or("the beat must reach its handler")?;
    assert_eq!(*event, LifecycleEvent::PermissionAutoResolved);
    assert_eq!(
        payload["matched_rule_identity"],
        json!("tool:write_diagram"),
        "the payload must carry the rule the policy matched"
    );
    assert_eq!(
        payload["action"],
        json!("allow"),
        "the payload must carry the resolution's wire name"
    );
    assert_eq!(
        payload["reason"],
        json!("allow rule"),
        "the payload must carry the resolution's reason"
    );
    assert!(
        payload.get("request_id").is_none(),
        "an auto-resolved record names no request, so its payload carries no id"
    );
    Ok(())
}

// endregion: --- Tests
