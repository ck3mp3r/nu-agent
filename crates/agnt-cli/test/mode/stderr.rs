//! The stderr mode's peer turn: one turn, attributed to the task it runs for,
//! and one write-back through the turn→terminal mapping.

use super::*;

use agnt_a2a::Part;
use agnt_runtime::bus::CancelEvent;
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::conversation::turn::TurnEnd;
use agnt_runtime::orchestrator::external::ExternalTask;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::{PermissionRecord, SessionRecord};
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::policy::{UiPolicy, Verbosity};

/// WHEN gate beats publish on the dispositions lane, THEN THE stderr drain
/// SHALL hand each to the renderer as
/// `RenderInput::Record(SessionRecord::Permission(_))`, in publication order —
/// the one shape the renderer already draws, unchanged by the lane split.
#[tokio::test]
async fn test_mode_stderr_drain_draws_gate_beats_from_the_dispositions_lane() -> Result<()> {
    // -- Setup & Fixtures: the drain's subscriptions, taken before the beats.
    let bus = agnt_runtime::bus::Bus::default();
    let mut rx = bus.dispositions().subscribe();
    let ids = ["perm-00000000000000b1", "perm-00000000000000b2"];
    for id in ids {
        bus.dispositions()
            .publish(requested(id))
            .map_err(|e| format!("the drain must be subscribed before the beat: {e:?}"))?;
    }

    // -- Exec: the arm takes one beat off the lane, then drains what queued.
    let first = rx
        .recv()
        .await
        .map_err(|_| "the lane must hand the first beat")?;
    let mut drawn: Vec<String> = Vec::new();
    let count = crate::mode::stderr::draw_permission_lane(&mut rx, first, |record| {
        if let SessionRecord::Permission(PermissionRecord::Requested { request_id, .. }) = record {
            drawn.push(request_id.as_str().to_string());
        }
    });

    // -- Check
    assert_eq!(count, ids.len(), "both queued beats are drawn in one wake");
    assert_eq!(
        drawn,
        ids.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
        "each beat reaches the renderer as the wrapped record, in publication order"
    );
    Ok(())
}

/// A gate's opening beat, naming the request it opens.
fn requested(request_id: &str) -> PermissionRecord {
    PermissionRecord::Requested {
        request_id: agnt_runtime::protocol::events::RequestId::from_minted(request_id),
        call: agnt_runtime::protocol::events::ToolCall::new(
            "nu",
            agnt_runtime::tools::handler::ToolSource::Builtin,
            "{}",
        ),
        rule_identity: "global:*".to_string(),
        scope: "global".to_string(),
        pattern: "*".to_string(),
        target_field: None,
        mode: None,
        summary: "{}".to_string(),
        shows_preview: false,
        preview: None,
    }
}

/// Every application path, rooted at a directory no test writes to.
fn test_paths() -> agnt_runtime::config::Paths {
    let dir = std::path::PathBuf::from("/tmp/agnt-cli-mode-test");
    agnt_runtime::config::Paths {
        config_path: dir.join("config.toml"),
        dotenv_path: dir.join(".env"),
        agents_dir: dir.join("agents"),
        copilot_token_dir: dir.join("copilot"),
        store_path: dir.join("store.json"),
        log_dir: dir.join("log"),
        audit_log_path: dir.join("audit.log"),
        secrets_path: dir.join("secrets"),
        models_cache_path: dir.join("models.json"),
        theme_path: dir.join("theme"),
        grammar_cache_dir: dir.join("grammar"),
    }
}

/// A runtime that runs one turn: it records the attribution the dispatch handed
/// it, publishes the turn's own spine bracket the way the executor does, and
/// reports the turn end it is scripted with.
struct PeerTurnRuntime {
    bus: agnt_runtime::bus::Bus,
    paths: agnt_runtime::config::Paths,
    agent_context: agnt_runtime::agent_context::AgentContext,
    task_ids: Vec<Option<String>>,
    turn_end: Option<TurnEnd>,
    /// Signalled once the turn is mid-flight, before the hold releases it.
    mid_turn: Option<tokio::sync::oneshot::Sender<()>>,
    /// Held open so a cancel can arrive while the turn runs.
    hold: Option<tokio::sync::oneshot::Receiver<()>>,
}

impl PeerTurnRuntime {
    fn new(bus: agnt_runtime::bus::Bus) -> Self {
        Self {
            bus,
            paths: test_paths(),
            agent_context: agnt_runtime::agent_context::AgentContext::default(),
            task_ids: Vec::new(),
            turn_end: None,
            mid_turn: None,
            hold: None,
        }
    }
}

impl CoreRuntime for PeerTurnRuntime {
    async fn execute_turn(
        &mut self,
        prompt: String,
        _context: Option<String>,
        span: Span,
        task_id: Option<String>,
    ) -> TurnEnd {
        self.task_ids.push(task_id.clone());
        let _ = self.bus.lifecycle().publish(LifecycleEvent::TurnStarted {
            prompt,
            task_id: task_id.clone(),
        });
        // Report the turn as mid-flight, then hold it open: the test controls
        // when the turn ends, so its cancel lands while the turn runs.
        if let Some(mid_turn) = self.mid_turn.take() {
            let _ = mid_turn.send(());
        }
        if let Some(hold) = self.hold.take() {
            let _ = hold.await;
        }
        let _ = self.bus.lifecycle().publish(LifecycleEvent::TurnCompleted {
            task_id,
            duration_ms: 0,
        });
        self.turn_end.clone().unwrap_or(TurnEnd::Completed {
            value: Value::string("peer response", span),
        })
    }
}

impl RuntimeAccess for PeerTurnRuntime {
    fn paths(&self) -> &agnt_runtime::config::Paths {
        &self.paths
    }

    fn agent_context(&self) -> &agnt_runtime::agent_context::AgentContext {
        &self.agent_context
    }

    fn bus_handle(&self) -> agnt_runtime::bus::Bus {
        self.bus.clone()
    }

    fn provider_name(&self) -> &str {
        "test"
    }

    fn model(&self) -> &str {
        "test/model"
    }

    fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        None
    }

    fn mcp_lifecycle_projection(&self) -> &[agnt_runtime::tools::mcp::runtime::McpServerLifecycle] {
        &[]
    }

    fn available_agent_summaries(&self) -> &[agnt_runtime::protocol::persona::PersonaSummary] {
        &[]
    }

    fn agent_identity(&self) -> Option<&str> {
        None
    }

    fn agent_icon(&self) -> Option<&str> {
        None
    }

    fn startup_plugin_config(&self) -> Option<&agnt_runtime::config::PluginConfig> {
        None
    }

    fn display_context(&self) -> agnt_runtime::plugin::DisplayContext {
        agnt_runtime::plugin::DisplayContext::default()
    }

    fn preview_refresher(&self) -> agnt_runtime::plugin::PreviewRefresher {
        agnt_runtime::plugin::PreviewRefresher::default()
    }

    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        tokio::spawn(future)
    }
}

impl SessionPersistence for PeerTurnRuntime {}

impl agnt_runtime::conversation::contracts::PluginSession for PeerTurnRuntime {
    async fn load_plugins(&mut self) {}

    fn observe_agent_events(
        &self,
        _agent_tx: &agnt_runtime::bus::AgentTx,
    ) -> Option<tokio::task::JoinHandle<()>> {
        None
    }

    fn observe_session_events(&mut self) -> Option<agnt_runtime::plugin::SessionObserver> {
        None
    }

    async fn shutdown_plugins(&mut self) {}

    fn plugin_summary(&self) -> Vec<agnt_runtime::bus::FactRecord> {
        Vec::new()
    }
}

/// WHEN stderr mode drains a peer task, THE turn's `TurnStarted`/`TurnCompleted`
/// spine rows SHALL carry that task's id, THE store SHALL transition through the
/// one mapping, and THE mapping SHALL publish one `TaskCompleted` row.
#[tokio::test]
async fn test_mode_run_stderr_mode_peer_turn_carries_the_task_id() -> Result<()> {
    // -- Setup & Fixtures
    let bus = agnt_runtime::bus::Bus::default();
    let mut lifecycle_rx = bus.lifecycle().subscribe();
    let mut runtime = PeerTurnRuntime::new(bus);
    let store = std::sync::Arc::new(InMemoryTaskStore::default());
    let task = store.create_task(None, None, None);
    store
        .update_status(&task.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;
    // The bridged channel is filled by the boundary, so the task is already
    // queued when the mode reaches for it.
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    tx.send(ExternalTask {
        task_id: task.id.clone(),
        context_id: "ctx-peer".to_string(),
        prompt: "a peer question".to_string(),
        message: agnt_runtime::orchestrator::external::ExternalMessage {
            role: agnt_runtime::orchestrator::external::ExternalRole::User,
            parts: vec![agnt_runtime::orchestrator::external::ExternalPart::Text {
                text: "a peer question".to_string(),
            }],
            message_id: "msg-peer-1".to_string(),
            extensions: None,
            metadata: None,
        },
        sender_url: "http://peer".to_string(),
        parent_task_id: None,
    })
    .await
    .map_err(|e| format!("the bridged channel must accept the task: {e}"))?;
    let a2a = A2aContext {
        external_task_rx: Some(rx),
        task_store: Some(std::sync::Arc::clone(&store)),
        ..Default::default()
    };

    // -- Exec
    let value = run_stderr_mode(
        &mut runtime,
        None,
        None,
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
        },
        false,
        agnt_render::ThemeName::default(),
        a2a,
    )
    .await
    .map_err(|e| format!("the stderr peer turn must complete: {e}"))?;

    // -- Check
    assert_eq!(
        value,
        Value::string("peer response", Span::unknown()),
        "the turn's response value is the mode's result"
    );
    assert_eq!(
        runtime.task_ids,
        vec![Some(task.id.clone())],
        "the peer turn must carry the task id the caller held in hand"
    );
    let mut rows = Vec::new();
    while let Ok(event) = lifecycle_rx.try_recv() {
        rows.push(event);
    }
    let attributed = |event: &LifecycleEvent| {
        matches!(
            event,
            LifecycleEvent::TurnStarted { task_id: Some(id), .. }
            | LifecycleEvent::TurnCompleted { task_id: Some(id), .. }
            if id == &task.id
        )
    };
    assert_eq!(
        rows.iter().filter(|event| attributed(event)).count(),
        2,
        "both turn steps must carry the peer task id; got: {rows:?}"
    );
    assert!(
        rows.contains(&LifecycleEvent::TaskCompleted {
            task_id: task.id.clone(),
            output: "peer response".to_string(),
        }),
        "the write-back must publish one task-terminal row; got: {rows:?}"
    );
    let updated = store.get_task(&task.id).map_err(|e| format!("{e:?}"))?;
    assert_eq!(updated.status.state, TaskState::Completed);
    let artifact = updated
        .artifacts
        .iter()
        .find(|artifact| artifact.name.as_deref() == Some("result"))
        .ok_or("the completed task should carry a result artifact")?;
    assert_eq!(
        artifact.parts,
        vec![Part::Text {
            text: "peer response".to_string()
        }],
        "the store records the turn's response text"
    );
    Ok(())
}

/// WHEN an A2A task cancel names the task the stderr turn is running, THE turn
/// bridge SHALL publish exactly one `CancelEvent::Requested` on the bus cancel
/// ring, and THE cancelled store row SHALL stay cancelled when the late
/// natural-end write-back fails on it.
#[tokio::test]
async fn test_mode_run_stderr_mode_task_cancel_publishes_one_requested_signal() -> Result<()> {
    // -- Setup & Fixtures
    let bus = agnt_runtime::bus::Bus::default();
    // Subscribe before the mode runs: the cancel ring delivers only to the
    // subscribers attached before the publish.
    let mut requested_rx = bus.cancel().subscribe();
    let mut runtime = PeerTurnRuntime::new(bus);
    let store = std::sync::Arc::new(InMemoryTaskStore::default());
    let (task_rx, task_id) = enqueue_peer_task(&store, "a peer question").await?;
    // The server moved the row to Canceled when it accepted the cancel, before
    // it sent the id.
    store
        .update_status(&task_id, TaskState::Canceled, None)
        .map_err(|e| format!("{e:?}"))?;
    let (mid_turn_tx, mid_turn_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    runtime.mid_turn = Some(mid_turn_tx);
    runtime.hold = Some(release_rx);
    let (cancel_tx, task_cancel_rx) = tokio::sync::mpsc::unbounded_channel();
    let a2a = A2aContext {
        external_task_rx: Some(task_rx),
        task_cancel_rx: Some(task_cancel_rx),
        task_store: Some(std::sync::Arc::clone(&store)),
        ..Default::default()
    };

    // -- Exec
    let mode = run_stderr_mode(
        &mut runtime,
        None,
        None,
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
        },
        false,
        agnt_render::ThemeName::default(),
        a2a,
    );
    let driver = async {
        mid_turn_rx
            .await
            .map_err(|e| format!("the turn must report itself mid-flight: {e}"))?;
        cancel_tx
            .send(task_id.clone())
            .map_err(|e| format!("the task-cancel channel must accept the id: {e}"))?;
        // The turn stays held until the bridge has forwarded the cancel, so the
        // signal provably arrives mid-turn.
        let event = tokio::time::timeout(std::time::Duration::from_secs(5), requested_rx.recv())
            .await
            .map_err(|_| "the bridge must forward the cancel before the turn ends")?
            .map_err(|e| format!("the cancel ring must deliver: {e}"))?;
        assert_eq!(event, CancelEvent::Requested);
        release_tx
            .send(())
            .map_err(|_| "the turn must still be held")?;
        Ok::<(), Box<dyn std::error::Error>>(())
    };
    let (value, driven) = tokio::join!(mode, driver);

    // -- Check
    driven?;
    let value = value.map_err(|e| format!("the stderr peer turn must complete: {e}"))?;
    assert_eq!(
        value,
        Value::string("peer response", Span::unknown()),
        "the turn's response value is the mode's result"
    );
    assert!(
        requested_rx.try_recv().is_err(),
        "the bridge must forward exactly one cancel signal"
    );
    let row = store.get_task(&task_id).map_err(|e| format!("{e:?}"))?;
    assert_eq!(
        row.status.state,
        TaskState::Canceled,
        "the late natural-end write-back must leave the cancelled row cancelled"
    );
    Ok(())
}

/// WHEN an A2A task cancel names a task other than the running turn's, THE
/// turn bridge SHALL NOT publish a cancel signal, and THE turn SHALL complete
/// naturally.
#[tokio::test]
async fn test_mode_run_stderr_mode_foreign_task_cancel_publishes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let bus = agnt_runtime::bus::Bus::default();
    let mut requested_rx = bus.cancel().subscribe();
    let mut runtime = PeerTurnRuntime::new(bus);
    let store = std::sync::Arc::new(InMemoryTaskStore::default());
    let (task_rx, task_id) = enqueue_peer_task(&store, "a peer question").await?;
    let (mid_turn_tx, mid_turn_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    runtime.mid_turn = Some(mid_turn_tx);
    runtime.hold = Some(release_rx);
    let (cancel_tx, task_cancel_rx) = tokio::sync::mpsc::unbounded_channel();
    let a2a = A2aContext {
        external_task_rx: Some(task_rx),
        task_cancel_rx: Some(task_cancel_rx),
        task_store: Some(std::sync::Arc::clone(&store)),
        ..Default::default()
    };

    // -- Exec
    let mode = run_stderr_mode(
        &mut runtime,
        None,
        None,
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
        },
        false,
        agnt_render::ThemeName::default(),
        a2a,
    );
    let driver = async {
        mid_turn_rx
            .await
            .map_err(|e| format!("the turn must report itself mid-flight: {e}"))?;
        cancel_tx
            .send("task-not-this-turn".to_string())
            .map_err(|e| format!("the task-cancel channel must accept the id: {e}"))?;
        // Hold the turn open long enough for the bridge's select arm to drain
        // the foreign id, then check nothing was published.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(
            requested_rx.try_recv().is_err(),
            "a cancel naming another task must publish no signal mid-turn"
        );
        release_tx
            .send(())
            .map_err(|_| "the turn must still be held")?;
        Ok::<(), Box<dyn std::error::Error>>(())
    };
    let (value, driven) = tokio::join!(mode, driver);

    // -- Check
    driven?;
    let value = value.map_err(|e| format!("the stderr peer turn must complete: {e}"))?;
    assert_eq!(
        value,
        Value::string("peer response", Span::unknown()),
        "the turn completes naturally when the cancel names another task"
    );
    assert_eq!(
        runtime.task_ids,
        vec![Some(task_id)],
        "the peer turn still carries the task id it runs for"
    );
    assert!(
        requested_rx.try_recv().is_err(),
        "a cancel naming another task must publish no signal"
    );
    Ok(())
}

// -- Test Support

/// Queue one peer task on the bridged channel and return its receiver and id.
async fn enqueue_peer_task(
    store: &std::sync::Arc<InMemoryTaskStore>,
    prompt: &str,
) -> Result<(tokio::sync::mpsc::Receiver<ExternalTask>, String)> {
    let task = store.create_task(None, None, None);
    store
        .update_status(&task.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;
    let (tx, rx) = tokio::sync::mpsc::channel(1);
    tx.send(ExternalTask {
        task_id: task.id.clone(),
        context_id: "ctx-peer".to_string(),
        prompt: prompt.to_string(),
        message: agnt_runtime::orchestrator::external::ExternalMessage {
            role: agnt_runtime::orchestrator::external::ExternalRole::User,
            parts: vec![agnt_runtime::orchestrator::external::ExternalPart::Text {
                text: prompt.to_string(),
            }],
            message_id: "msg-peer-cancel".to_string(),
            extensions: None,
            metadata: None,
        },
        sender_url: "http://peer".to_string(),
        parent_task_id: None,
    })
    .await
    .map_err(|e| format!("the bridged channel must accept the task: {e}"))?;
    Ok((rx, task.id))
}
