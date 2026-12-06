//! The agent-class observer loop: the identity an agent record carries is the
//! snapshot's, read at the dispatch that delivers it.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agnt_kernel::bus::{AgentEvent, AgentTx};
use serde_json::json;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::agent_context::AgentContext;
use crate::plugin::events::{LifecycleEvent, LifecycleHandlers};
use crate::plugin::observer::spawn_agent;

use super::{ContextObservation, ContextProbe, OBSERVER_WAIT};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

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
