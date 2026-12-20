use super::*;

use agnt_a2a::{
    A2aCompletionEvent, InMemoryTaskStore, IncomingTask, Message, Part, Role, TaskState,
};
use agnt_runtime::config::AgentsConfig;
use agnt_runtime::orchestrator::external::{
    ExternalPart, ExternalRole, ExternalTaskState, ExternalTaskStore,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A per-test directory: persona resolution is a filesystem read.
fn unique_temp_dir(tag: &str) -> Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(format!("agnt-cli-a2a-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// An incoming task from a remote agent.
fn incoming_task(context_id: Option<&str>) -> IncomingTask {
    IncomingTask {
        task_id: "task-1".to_string(),
        message: Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: "hello peer".to_string(),
            }],
            message_id: "msg-1".to_string(),
            extensions: None,
            metadata: None,
        },
        sender_url: "http://peer".to_string(),
        context_id: context_id.map(str::to_string),
        parent_task_id: None,
    }
}

/// An incoming task that uses every field the protocol allows: every part kind,
/// extensions, and metadata on the message.
fn full_incoming_task() -> IncomingTask {
    let mut message_metadata = std::collections::HashMap::new();
    message_metadata.insert("trace".to_string(), serde_json::json!("abc-123"));

    IncomingTask {
        task_id: "task-42".to_string(),
        message: Message {
            role: Role::Agent,
            parts: vec![
                Part::Text {
                    text: "please summarise".to_string(),
                },
                Part::File {
                    file: agnt_a2a::FileContent {
                        url: "https://peer/data.csv".to_string(),
                        filename: "data.csv".to_string(),
                        media_type: "text/csv".to_string(),
                    },
                },
                Part::Data {
                    data: agnt_a2a::DataContent {
                        media_type: "application/json".to_string(),
                        schema: serde_json::json!({"rows": 2}),
                    },
                },
            ],
            message_id: "msg-42".to_string(),
            extensions: Some(vec!["https://a2a.example/ext".to_string()]),
            metadata: Some(message_metadata),
        },
        sender_url: "http://peer:7777".to_string(),
        context_id: Some("ctx-42".to_string()),
        parent_task_id: Some("parent-7".to_string()),
    }
}

/// The terminal task a completion event carries, with every field populated.
fn full_completion_task() -> Result<agnt_a2a::Task> {
    let mut metadata = std::collections::HashMap::new();
    metadata.insert("trace".to_string(), serde_json::json!("abc-123"));
    let mut artifact_metadata = std::collections::HashMap::new();
    artifact_metadata.insert("rows".to_string(), serde_json::json!(2));
    let timestamp = chrono::DateTime::from_timestamp(1_700_000_000, 0).ok_or("valid timestamp")?;

    Ok(agnt_a2a::Task {
        id: "afa1fbf3-1111-2222-3333-444444444444".to_string(),
        context_id: Some("ctx-9".to_string()),
        parent_task_id: Some("parent-7".to_string()),
        status: agnt_a2a::TaskStatus {
            state: TaskState::Completed,
            timestamp,
            message: Some(Message {
                role: Role::Agent,
                parts: vec![Part::Text {
                    text: "done".to_string(),
                }],
                message_id: "msg-status-1".to_string(),
                extensions: None,
                metadata: None,
            }),
        },
        history: Some(vec![Message {
            role: Role::User,
            parts: vec![Part::Text {
                text: "do it".to_string(),
            }],
            message_id: "msg-1".to_string(),
            extensions: None,
            metadata: None,
        }]),
        artifacts: vec![agnt_a2a::Artifact {
            artifact_id: "artifact-1".to_string(),
            name: Some("result".to_string()),
            parts: vec![
                Part::File {
                    file: agnt_a2a::FileContent {
                        url: "https://peer/out.txt".to_string(),
                        filename: "out.txt".to_string(),
                        media_type: "text/plain".to_string(),
                    },
                },
                Part::Data {
                    data: agnt_a2a::DataContent {
                        media_type: "application/json".to_string(),
                        schema: serde_json::json!({"ok": true}),
                    },
                },
            ],
            metadata: Some(artifact_metadata),
        }],
        created_at: Some(timestamp),
        metadata: Some(metadata),
    })
}

/// A context that owns the raw task and completion channels.
fn context_with_channels(
    task_rx: tokio::sync::mpsc::Receiver<IncomingTask>,
    completion_rx: tokio::sync::mpsc::Receiver<A2aCompletionEvent>,
) -> A2aContext {
    A2aContext {
        task_rx: Some(task_rx),
        completion_rx: Some(completion_rx),
        ..Default::default()
    }
}

#[tokio::test]
async fn test_dispatch_a2a_bridge_forwards_task_context_and_prompt() -> Result<()> {
    // -- Setup & Fixtures
    let (task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (_completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let mut a2a = context_with_channels(task_rx, completion_rx);
    assert!(task_tx.send(incoming_task(Some("ctx-abc"))).await.is_ok());

    // -- Exec
    a2a.bridge_a2a_channels();
    let task = a2a
        .external_task_rx
        .as_mut()
        .ok_or("bridge should install an external task receiver")?
        .recv()
        .await
        .ok_or("bridge should forward the queued task")?;

    // -- Check
    assert_eq!(task.task_id, "task-1");
    assert_eq!(task.context_id, "ctx-abc");
    assert_eq!(
        task.message.extensions, None,
        "an absent extensions list is not defaulted"
    );
    assert_eq!(
        task.message.metadata, None,
        "absent metadata is not defaulted"
    );
    assert_eq!(
        task.parent_task_id, None,
        "an absent parent task id stays absent"
    );
    assert!(task.prompt.starts_with("[A2A] hello peer"));
    assert!(
        !task.prompt.contains("Context:"),
        "the context rides the record, not the prompt: {}",
        task.prompt
    );
    Ok(())
}

/// WHEN an incoming task carries every part kind, extensions and metadata, THE
/// bridge SHALL carry them all into the typed record: nothing is reduced to the
/// rendered prompt.
#[tokio::test]
async fn test_dispatch_a2a_bridge_converts_an_incoming_task_without_loss() -> Result<()> {
    // -- Setup & Fixtures
    let (task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (_completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let mut a2a = context_with_channels(task_rx, completion_rx);
    let incoming = full_incoming_task();
    assert!(task_tx.send(incoming.clone()).await.is_ok());

    // -- Exec
    a2a.bridge_a2a_channels();
    let task = a2a
        .external_task_rx
        .as_mut()
        .ok_or("bridge should install an external task receiver")?
        .recv()
        .await
        .ok_or("bridge should forward the queued task")?;

    // -- Check: the identity and envelope fields, field for field.
    assert_eq!(task.task_id, incoming.task_id);
    assert_eq!(task.context_id, "ctx-42");
    assert_eq!(task.sender_url, incoming.sender_url);
    assert_eq!(task.parent_task_id, incoming.parent_task_id);

    // -- Check: the message carries every part, typed.
    assert_eq!(
        task.message.role,
        agnt_runtime::orchestrator::external::ExternalRole::Agent
    );
    assert_eq!(task.message.message_id, incoming.message.message_id);
    assert_eq!(task.message.extensions, incoming.message.extensions);
    assert_eq!(task.message.metadata, incoming.message.metadata);
    assert_eq!(task.message.parts.len(), 3, "every part survives the seam");
    assert_eq!(
        task.message.parts[0],
        agnt_runtime::orchestrator::external::ExternalPart::Text {
            text: "please summarise".to_string(),
        }
    );
    assert_eq!(
        task.message.parts[1],
        agnt_runtime::orchestrator::external::ExternalPart::File {
            file: agnt_runtime::orchestrator::external::ExternalFileContent {
                url: "https://peer/data.csv".to_string(),
                filename: "data.csv".to_string(),
                media_type: "text/csv".to_string(),
            },
        }
    );
    assert_eq!(
        task.message.parts[2],
        agnt_runtime::orchestrator::external::ExternalPart::Data {
            data: agnt_runtime::orchestrator::external::ExternalDataContent {
                media_type: "application/json".to_string(),
                schema: serde_json::json!({"rows": 2}),
            },
        }
    );

    // -- Check: the prompt is the terse line, the data rides the record.
    assert_eq!(task.prompt, "[A2A] please summarise");
    Ok(())
}

/// A task with no carried context id cannot happen: the server's send handlers
/// resolve one before publishing. If it does happen, the bridge must drop the
/// task rather than mint a context the loop's session attach would not name.
#[tokio::test]
async fn test_dispatch_a2a_bridge_drops_a_task_without_a_carried_context_id() -> Result<()> {
    // -- Setup & Fixtures
    let (task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (_completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let mut a2a = context_with_channels(task_rx, completion_rx);
    assert!(task_tx.send(incoming_task(None)).await.is_ok());

    // -- Exec
    a2a.bridge_a2a_channels();
    let forwarded = a2a
        .external_task_rx
        .as_mut()
        .ok_or("bridge should install an external task receiver")?
        .recv()
        .await;

    // -- Check
    assert!(
        forwarded.is_none(),
        "the bridge must not mint a context id of its own"
    );
    Ok(())
}

/// WHEN a completion reaches the bridge, THE bridge SHALL forward it as data —
/// the remote task's id and the peer's label — and SHALL derive no rendering:
/// the runtime draws the row from the record it receives.
#[tokio::test]
async fn test_dispatch_a2a_bridge_forwards_the_completion_record() -> Result<()> {
    // -- Setup & Fixtures
    let (_task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let mut a2a = context_with_channels(task_rx, completion_rx);
    let store = InMemoryTaskStore::default();
    let task = store.create_task(Some("ctx-9".to_string()), None, None);
    store
        .update_status(&task.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;
    store
        .update_status(&task.id, TaskState::Completed, None)
        .map_err(|e| format!("{e:?}"))?;
    let completed_id = task.id.clone();
    let event = A2aCompletionEvent {
        task,
        agent_name: "peer".to_string(),
    };
    assert!(completion_tx.send(event).await.is_ok());

    // -- Exec
    a2a.bridge_a2a_channels();
    let completion = a2a
        .external_completion_rx
        .as_mut()
        .ok_or("bridge should install an external completion receiver")?
        .recv()
        .await
        .ok_or("bridge should forward the queued completion")?;

    // -- Check: the forwarded notification is the data the runtime renders from.
    assert_eq!(
        completion.task_id, completed_id,
        "the completed task's id keys the notification"
    );
    assert_eq!(completion.agent_label, "peer");
    assert_eq!(completion.task.id, completed_id);
    Ok(())
}

/// WHEN an `A2aCompletionEvent` carries a full terminal task, THE bridge SHALL
/// project every field into the runtime record: nothing is reduced to a prompt.
#[tokio::test]
async fn test_dispatch_a2a_bridge_converts_a_completion_without_loss() -> Result<()> {
    // -- Setup & Fixtures
    let (_task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let mut a2a = context_with_channels(task_rx, completion_rx);
    let source = full_completion_task()?;
    let event = A2aCompletionEvent {
        task: source.clone(),
        agent_name: "peer".to_string(),
    };
    assert!(completion_tx.send(event).await.is_ok());

    // -- Exec
    a2a.bridge_a2a_channels();
    let completion = a2a
        .external_completion_rx
        .as_mut()
        .ok_or("bridge should install an external completion receiver")?
        .recv()
        .await
        .ok_or("bridge should forward the queued completion")?;

    // -- Check: the envelope keeps the full id and the label.
    assert_eq!(
        completion.task_id, source.id,
        "the full untruncated id keys the completion"
    );
    assert_eq!(completion.agent_label, "peer");

    // -- Check: every field of the task reaches the projection record.
    let record = &completion.task;
    assert_eq!(record.id, source.id);
    assert_eq!(record.context_id, source.context_id);
    assert_eq!(record.parent_task_id, source.parent_task_id);
    assert_eq!(record.status.state, ExternalTaskState::Completed);
    assert_eq!(record.status.timestamp, source.status.timestamp);
    let status_message = record
        .status
        .message
        .as_ref()
        .ok_or("the status message should survive the seam")?;
    assert_eq!(status_message.message_id, "msg-status-1");
    assert_eq!(status_message.role, ExternalRole::Agent);
    assert_eq!(status_message.parts.len(), 1);

    let history = record
        .history
        .as_ref()
        .ok_or("the history should survive the seam")?;
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].role, ExternalRole::User);

    assert_eq!(record.artifacts.len(), 1);
    let artifact = &record.artifacts[0];
    assert_eq!(artifact.artifact_id, "artifact-1");
    assert_eq!(artifact.name.as_deref(), Some("result"));
    assert_eq!(artifact.parts.len(), 2, "both part kinds survive");
    assert!(
        matches!(&artifact.parts[0], ExternalPart::File { file } if file.filename == "out.txt"),
        "the file part keeps its content: {:?}",
        artifact.parts[0]
    );
    assert!(
        matches!(&artifact.parts[1], ExternalPart::Data { data } if data.media_type == "application/json"),
        "the data part keeps its content: {:?}",
        artifact.parts[1]
    );
    assert_eq!(artifact.metadata, source.artifacts[0].metadata);
    assert_eq!(record.created_at, source.created_at);
    assert_eq!(record.metadata, source.metadata);
    Ok(())
}

/// WHEN the same logical task is serialized as the transport's `Task` and as the
/// record this bridge projects, THE two JSON values SHALL be equal: the
/// dispatched block speaks the wire dialect, not a dialect of its own.
#[tokio::test]
async fn test_dispatch_a2a_bridge_completion_record_matches_the_transport_json() -> Result<()> {
    // -- Setup & Fixtures
    let (_task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let mut a2a = context_with_channels(task_rx, completion_rx);
    let source = full_completion_task()?;
    let event = A2aCompletionEvent {
        task: source.clone(),
        agent_name: "peer".to_string(),
    };
    assert!(completion_tx.send(event).await.is_ok());

    // -- Exec
    a2a.bridge_a2a_channels();
    let completion = a2a
        .external_completion_rx
        .as_mut()
        .ok_or("bridge should install an external completion receiver")?
        .recv()
        .await
        .ok_or("bridge should forward the queued completion")?;

    // -- Check: one JSON shape, so a reader of the block reads the wire shape.
    let wire = serde_json::to_value(&source)?;
    let record = serde_json::to_value(&completion.task)?;
    assert_eq!(
        record, wire,
        "the projection must serialize exactly as the transport task"
    );
    Ok(())
}

#[test]
fn test_dispatch_a2a_gate_rejects_through_the_raw_store() -> Result<()> {
    // -- Setup & Fixtures
    let store = Arc::new(InMemoryTaskStore::default());
    let task = store.create_task(None, None, None);
    store
        .update_status(&task.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;
    let gate = crate::mode::A2aExternalTaskGate::new(Arc::clone(&store));

    // -- Exec
    let rejected = gate.reject_task(&task.id, "worker busy");
    let unknown = gate.reject_task("unknown-task", "worker busy");

    // -- Check
    assert!(rejected.is_ok());
    assert!(unknown.is_err());
    assert_eq!(
        store
            .get_task(&task.id)
            .map_err(|e| format!("{e:?}"))?
            .status
            .state,
        TaskState::Rejected
    );
    Ok(())
}

#[test]
fn test_dispatch_a2a_gate_reports_terminal_store_states() -> Result<()> {
    // -- Setup & Fixtures
    let store = Arc::new(InMemoryTaskStore::default());
    let gate = crate::mode::A2aExternalTaskGate::new(Arc::clone(&store));
    let mut terminal_ids = Vec::new();
    for state in [
        TaskState::Completed,
        TaskState::Failed,
        TaskState::Canceled,
        TaskState::Rejected,
    ] {
        let task = store.create_task(None, None, None);
        // `Canceled` and `Rejected` are reachable from `Submitted` too, so the
        // `Working` step only matters for the two states that need it.
        store
            .update_status(&task.id, TaskState::Working, None)
            .map_err(|e| format!("{e:?}"))?;
        store
            .update_status(&task.id, state.clone(), None)
            .map_err(|e| format!("{e:?}"))?;
        terminal_ids.push((task.id, state));
    }
    let working = store.create_task(None, None, None);
    store
        .update_status(&working.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;

    // -- Exec & Check
    for (task_id, state) in &terminal_ids {
        assert!(
            gate.is_task_terminal(task_id),
            "the gate must report {state:?} as terminal"
        );
    }
    assert!(
        !gate.is_task_terminal(&working.id),
        "the gate must report a working task as live"
    );
    assert!(
        !gate.is_task_terminal("unknown-task"),
        "the gate must report an id the store does not hold as live"
    );
    Ok(())
}

#[test]
fn test_dispatch_a2a_peer_tool_definitions_map_registry_one_to_one() -> Result<()> {
    // -- Setup & Fixtures
    let registry = agnt_a2a::a2a_tool_defs();

    // -- Exec
    let definitions = peer_tool_definitions(true)?;
    let disabled = peer_tool_definitions(false)?;

    // -- Check
    assert_eq!(definitions.len(), registry.len());
    for (definition, expected) in definitions.iter().zip(registry.iter()) {
        assert_eq!(definition.name.as_str(), expected.name.as_str());
        assert_eq!(definition.description, expected.description);
        assert_eq!(definition.parameters, expected.parameters);
    }

    let names: Vec<&str> = definitions.iter().map(|d| d.name.as_str()).collect();
    for expected in ["tasks_send", "tasks_get", "tasks_list"] {
        assert!(
            names.contains(&expected),
            "{expected} must be advertised, got: {names:?}"
        );
    }
    assert!(disabled.is_empty());
    Ok(())
}

/// WHEN the `agent a2a` entry point is asked whether it serves a mode, THEN every
/// mode is served: headless is the standing log, TUI is the interactive screen,
/// and TTY hosts the prompt loop over the same bridged lanes.
#[cfg(feature = "tty")]
#[test]
fn test_dispatch_a2a_serves_every_mode() -> Result<()> {
    // -- Exec & Check
    for mode in [AgentMode::Tui, AgentMode::Tty, AgentMode::Headless] {
        mode.ensure_a2a_entry_served()
            .map_err(|e| format!("{mode:?} must be served: {e}"))?;
    }
    Ok(())
}

/// WHEN the build has no `tty` feature and the `agent a2a` entry point is asked
/// whether it serves a mode, THEN TTY is refused by name, and the refusal says
/// how to rebuild with the feature, while TUI and headless stay served.
#[cfg(not(feature = "tty"))]
#[test]
fn test_dispatch_a2a_refuses_tty_without_the_feature() -> Result<()> {
    // -- Setup & Fixtures
    let served = [AgentMode::Tui, AgentMode::Headless];

    // -- Exec
    let err = AgentMode::Tty
        .ensure_a2a_entry_served()
        .err()
        .ok_or("a tty run must be refused without the tty feature")?;

    // -- Check
    let message = err.to_string();
    assert!(
        message.contains("no tty surface"),
        "the refusal names what the build lacks: {message}"
    );
    assert!(
        message.contains("cargo feature `tty`"),
        "the refusal names the feature: {message}"
    );
    assert!(
        message.contains("cargo build -p agnt-cli --features tty"),
        "the refusal names the rebuild command: {message}"
    );
    for mode in served {
        mode.ensure_a2a_entry_served()
            .map_err(|e| format!("{mode:?} must be served: {e}"))?;
    }
    Ok(())
}

/// WHEN the TTY arm has a terminal to read keys from, THEN the run is served: the
/// loop hosts and the server's lanes feed it.
#[test]
fn test_dispatch_a2a_serves_tty_with_a_terminal() -> Result<()> {
    // -- Exec
    AgentMode::Tty.ensure_surface_served(true)?;

    // -- Check
    Ok(())
}

/// WHEN the TTY arm has no terminal to read keys from, THEN the run is refused by
/// name: the subcommand takes no prompt to fall back to, so there is no loop to
/// host, and the refusal names the mode that needs none.
#[test]
fn test_dispatch_a2a_refuses_tty_without_a_terminal() -> Result<()> {
    // -- Exec
    let err = AgentMode::Tty
        .ensure_surface_served(false)
        .err()
        .ok_or("a terminal-less tty run must be refused")?;

    // -- Check
    assert!(
        err.to_string().contains("needs a terminal"),
        "the refusal names what is missing: {err}"
    );
    assert!(
        err.to_string().contains("--mode headless"),
        "the refusal names the mode that needs no terminal: {err}"
    );
    Ok(())
}

/// WHEN a mode that reads no keys is asked for its surface, THEN it is served
/// with or without a terminal: only the loop depends on one.
#[test]
fn test_dispatch_a2a_serves_headless_without_a_terminal() -> Result<()> {
    // -- Exec & Check
    for mode in [AgentMode::Tui, AgentMode::Headless] {
        for has_terminal in [true, false] {
            mode.ensure_surface_served(has_terminal).map_err(|e| {
                format!("{mode:?} with a terminal of {has_terminal} must be served: {e}")
            })?;
        }
    }
    Ok(())
}

/// A peer's identity, hook envelopes, facts, and agent card all stamp from the
/// persona, so a peer must name its own. The configured default is an
/// interactive convenience; it must not satisfy a mesh peer boot.
#[test]
fn test_dispatch_a2a_peer_boot_refuses_without_an_explicit_agent() -> Result<()> {
    // -- Setup & Fixtures
    // `AgentsConfig::default()` resolves `planner`, so the default persona is
    // available -- exactly the case that used to stamp an anonymous peer.
    let dir = unique_temp_dir("peer-no-agent")?;
    let agents_config = AgentsConfig::default();

    // -- Exec
    let err = resolve_peer_persona_from_clap(None, None, &agents_config, &dir, &dir)
        .err()
        .ok_or("a peer boot without --agent must refuse to serve")?;

    // -- Check
    assert!(err.to_string().contains("--agent"), "err={err}");

    std::fs::remove_dir_all(&dir)?;
    Ok(())
}

#[test]
fn test_dispatch_a2a_peer_boot_binds_the_explicit_agent_slug() -> Result<()> {
    // -- Setup & Fixtures
    let dir = unique_temp_dir("peer-explicit-agent")?;
    std::fs::write(
        dir.join("reviewer.md"),
        "---\nname: Reviewer\ndescription: reviews\n---\nReview.",
    )?;
    let agents_config = AgentsConfig::default();

    // -- Exec
    let resolution = resolve_peer_persona_from_clap(
        Some("reviewer".to_string()),
        None,
        &agents_config,
        &dir,
        &dir,
    )?;

    // -- Check
    assert_eq!(resolution.agent_slug.as_deref(), Some("reviewer"));
    assert_eq!(
        resolution.persona.as_ref().and_then(|p| p.name.as_deref()),
        Some("Reviewer")
    );

    std::fs::remove_dir_all(&dir)?;
    Ok(())
}
