//! The lifecycle seam's contract: a notification is delivered in-process, every
//! matching handler runs in declaration order, and a handler that fails or runs
//! past its deadline costs a log line and nothing else.
//!
//! Every test drives [`LifecycleHandlers`] through its own handler type, so the
//! seam is exercised without a subprocess; the deadline test drives the
//! production script handler on a session engine.

// region:    --- Modules

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agnt_kernel::bus::{LifecycleEvent as SessionEvent, PromptStamps};
use agnt_kernel::plugin::PluginCapability;
use nu_protocol::Signals;
use serde_json::{Value, json};

use super::{
    LifecycleContext, LifecycleError, LifecycleEvent, LifecycleHandler, LifecycleHandlers,
    ScriptLifecycleHandler,
};
use crate::plugin::observer::{TurnFold, dispatch_timestamp, session_event};
use crate::plugin::{EmbeddedEngine, HostServices};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test doubles

/// One delivered notification, as the handler read it.
struct Delivered {
    handler: &'static str,
    event: LifecycleEvent,
    cwd: String,
    record: Value,
}

/// What a test handler answers.
enum Reply {
    /// The observation landed.
    Landed,
    /// The observation failed.
    Failed,
}

/// A handler that records every notification it reads and answers `reply`.
struct RecordingHandler {
    name: &'static str,
    reply: Reply,
    delivered: Arc<Mutex<Vec<Delivered>>>,
}

impl RecordingHandler {
    /// The handlers `replies` names, sharing one record of what was delivered.
    fn handlers(
        replies: impl IntoIterator<Item = (&'static str, Reply)>,
    ) -> (Vec<Self>, Arc<Mutex<Vec<Delivered>>>) {
        let delivered = Arc::new(Mutex::new(Vec::new()));
        let handlers = replies
            .into_iter()
            .map(|(name, reply)| Self {
                name,
                reply,
                delivered: Arc::clone(&delivered),
            })
            .collect();
        (handlers, delivered)
    }
}

impl LifecycleHandler for RecordingHandler {
    async fn notify(
        &self,
        event: LifecycleEvent,
        context: &LifecycleContext,
    ) -> core::result::Result<(), LifecycleError> {
        self.delivered
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .push(Delivered {
                handler: self.name,
                event,
                cwd: context.cwd.clone(),
                record: LifecycleEvent::script_record(context),
            });
        match self.reply {
            Reply::Landed => Ok(()),
            Reply::Failed => Err(LifecycleError::Evaluation {
                plugin: self.name.to_string(),
                command: "on_turn_completed",
                message: "failing-journal could not record: remember the milk".to_string(),
            }),
        }
    }
}

// endregion: --- Test doubles

// region:    --- Tests

/// WHEN a plugin declares OnAgentStarted, THE harness SHALL invoke its handler
/// in-process on agent start, with the context the script reads.
#[tokio::test]
async fn test_plugin_events_agent_start_reaches_its_handler() -> Result<()> {
    // -- Setup & Fixtures
    let (start, delivered) = RecordingHandler::handlers([("journal", Reply::Landed)]);
    let (turn, _turn_delivered) = RecordingHandler::handlers([("recall", Reply::Landed)]);
    let handlers = LifecycleHandlers::new([
        (
            LifecycleEvent::AgentStarted,
            start.into_iter().next().ok_or("one handler")?,
        ),
        (
            LifecycleEvent::TurnCompleted,
            turn.into_iter().next().ok_or("one handler")?,
        ),
    ]);
    let context = LifecycleContext {
        cwd: "/work".to_string(),
        ..LifecycleContext::default()
    };

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::AgentStarted, &context)
        .await;

    // -- Check
    let delivered = delivered
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    assert_eq!(delivered.len(), 1, "only the agent-start handler runs");
    assert_eq!(delivered[0].handler, "journal");
    assert_eq!(delivered[0].event, LifecycleEvent::AgentStarted);
    assert_eq!(delivered[0].cwd, "/work");
    Ok(())
}

/// WHEN a handler fails, THE dispatch SHALL still deliver the event to the
/// handlers declared after it: one plugin's failure is not another's silence.
#[tokio::test]
async fn test_plugin_events_every_handler_of_the_event_still_runs() -> Result<()> {
    // -- Setup & Fixtures
    let (handlers, delivered) = RecordingHandler::handlers([
        ("failing-journal", Reply::Failed),
        ("second-journal", Reply::Landed),
    ]);
    let handlers = LifecycleHandlers::new(
        handlers
            .into_iter()
            .map(|handler| (LifecycleEvent::TurnCompleted, handler)),
    );
    let context = LifecycleContext {
        cwd: "/work".to_string(),
        prompt: "remember the milk".to_string(),
        ..LifecycleContext::default()
    };

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::TurnCompleted, &context)
        .await;

    // -- Check
    let order = delivered
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .iter()
        .map(|entry| entry.handler)
        .collect::<Vec<_>>();
    assert_eq!(order, vec!["failing-journal", "second-journal"]);
    Ok(())
}

/// WHEN a plugin declares OnAgentStarted, THE script-backed handler SHALL evaluate
/// the plugin's own command on the session's engine: the observation lands
/// in-process, with no `nu` subprocess of the agent's own.
#[tokio::test]
async fn test_plugin_events_script_handler_runs_the_declared_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script("def on_agent_started [context] { 'started' | save --force ($context.cwd | path join 'agent-start.txt') }")
        .await?;
    let marker = temp.path().join("agent-start.txt");
    let handlers = LifecycleHandlers::new([(
        LifecycleEvent::AgentStarted,
        ScriptLifecycleHandler {
            plugin: "journal".to_string(),
            engine,
            timeout: Duration::from_secs(10),
        },
    )]);
    let context = LifecycleContext {
        cwd: directory_of(&marker)?,
        ..LifecycleContext::default()
    };

    // -- Exec
    handlers
        .dispatch(LifecycleEvent::AgentStarted, &context)
        .await;

    // -- Check
    assert_eq!(
        std::fs::read_to_string(&marker)?,
        "started",
        "the handler must have written its journal through the session's engine"
    );
    Ok(())
}

/// WHEN a script handler runs past its deadline, THE dispatch SHALL answer the
/// deadline instead of waiting, so one stuck script cannot hold the observer.
#[tokio::test]
async fn test_plugin_events_script_handler_stops_at_its_deadline() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script("def on_agent_started [context] { sleep 300ms; null }")
        .await?;
    let timeout = Duration::from_millis(50);
    let handlers = LifecycleHandlers::new([(
        LifecycleEvent::AgentStarted,
        ScriptLifecycleHandler {
            plugin: "stuck".to_string(),
            engine,
            timeout,
        },
    )]);
    let context = LifecycleContext {
        cwd: temp.path().to_string_lossy().into_owned(),
        ..LifecycleContext::default()
    };

    // -- Exec
    let started = tokio::time::Instant::now();
    handlers
        .dispatch(LifecycleEvent::AgentStarted, &context)
        .await;
    let waited = started.elapsed();

    // -- Check
    assert!(
        waited < Duration::from_secs(1),
        "the dispatch must stop at the deadline, not wait for the script; waited {waited:?}"
    );
    Ok(())
}

/// WHEN the spine reports a prompt, a session start, and identity switches, THE
/// `session_event` mapping SHALL stamp no identity into the context: the observer
/// owns that stamp, so a prompt's own stamps and a switch's target stay payload
/// data, and the record a dispatched handler reads SHALL carry the producer's own
/// dispatch instant.
#[tokio::test]
async fn test_plugin_events_spine_records_stamp_no_identity() -> Result<()> {
    // -- Setup & Fixtures
    let (handlers, delivered) = RecordingHandler::handlers([("journal", Reply::Landed)]);
    let handlers = LifecycleHandlers::new(
        handlers
            .into_iter()
            .map(|handler| (LifecycleEvent::ModelSwitched, handler)),
    );
    let mut context = LifecycleContext {
        cwd: "/work".to_string(),
        ..LifecycleContext::default()
    };
    let mut turn = TurnFold::default();

    // -- Exec
    assert_eq!(
        session_event(
            SessionEvent::PromptSubmitted {
                text: "remember the milk".to_string(),
                task_id: None,
                stamps: PromptStamps {
                    model: Some("heavy".to_string()),
                    agent: Some("planner".to_string()),
                    ..PromptStamps::default()
                },
            },
            &mut context,
            &mut turn,
        ),
        None,
        "a submitted prompt names no lifecycle capability"
    );
    assert_eq!(
        context.agent, None,
        "the prompt's own stamps are payload data, never the context's identity"
    );
    assert_eq!(context.model, None);

    assert_eq!(
        session_event(
            SessionEvent::SessionStarted {
                session_id: "session-1".to_string(),
                hydrated: false,
            },
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::SessionStarted)
    );
    assert_eq!(context.session_id, "session-1");

    // The identity the observer stamped before the record: the mapping keeps it.
    context.agent = Some("researcher".to_string());
    context.model = Some("provider/model".to_string());

    assert_eq!(
        session_event(
            SessionEvent::AgentSwitched {
                from: Some("planner".to_string()),
                to: "reviewer".to_string(),
            },
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::AgentSwitched)
    );
    assert_eq!(
        context.payload,
        json!({ "from": "planner", "to": "reviewer" }),
        "the switch is the record's own data"
    );
    assert_eq!(
        context.agent.as_deref(),
        Some("researcher"),
        "a switch record must not stamp the identity the observer reads"
    );

    assert_eq!(
        session_event(
            SessionEvent::ModelSwitched {
                from: "heavy".to_string(),
                to: "light".to_string(),
            },
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::ModelSwitched)
    );
    assert_eq!(
        context.payload,
        json!({ "from": "heavy", "to": "light" }),
        "the switch is the record's own data"
    );
    assert_eq!(context.model.as_deref(), Some("provider/model"));

    assert_eq!(
        session_event(
            SessionEvent::SessionSwitched {
                from: Some("session-1".to_string()),
                to: "session-2".to_string(),
            },
            &mut context,
            &mut turn,
        ),
        None,
        "a switched session names no lifecycle capability"
    );
    assert_eq!(context.session_id, "session-2");

    context.timestamp = dispatch_timestamp();
    handlers
        .dispatch(LifecycleEvent::ModelSwitched, &context)
        .await;

    // -- Check
    let delivered = delivered
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let record = &delivered
        .first()
        .ok_or("the model-switch handler must have been delivered")?
        .record;
    assert_eq!(record["agent"], json!("researcher"));
    assert_eq!(record["model"], json!("provider/model"));
    assert_eq!(record["session_id"], json!("session-2"));
    let timestamp = record["timestamp"]
        .as_str()
        .ok_or("the record must carry the dispatch timestamp as a string")?;
    chrono::DateTime::parse_from_rfc3339(timestamp)?;
    Ok(())
}

/// Every lifecycle capability subscribes to its own event: the nineteen events
/// are distinct, and `tool` and `on_prompt` name no event at all.
#[test]
fn test_plugin_events_every_lifecycle_capability_subscribes_to_its_own_event() -> Result<()> {
    // -- Setup & Fixtures
    let events = LifecycleEvent::ALL;
    let mut capabilities = events
        .iter()
        .map(|event| event.capability())
        .collect::<Vec<_>>();
    capabilities.sort_by_key(|capability| capability.as_str());
    capabilities.dedup();

    // -- Exec & Check
    assert_eq!(
        capabilities.len(),
        events.len(),
        "every lifecycle event must name a distinct capability"
    );
    for event in events {
        assert_eq!(
            LifecycleEvent::subscribed(event.capability()),
            Some(event),
            "{event:?} must be the event its capability subscribes to"
        );
        assert_eq!(
            event.command(),
            event.capability().as_str(),
            "the handler command must be the capability's own wire name"
        );
    }
    assert_eq!(
        LifecycleEvent::subscribed(PluginCapability::Tool),
        None,
        "a tool contributes tools, so it names no notification"
    );
    assert_eq!(
        LifecycleEvent::subscribed(PluginCapability::OnPrompt),
        None,
        "an `on_prompt` handler augments the prompt, so it names no notification"
    );
    Ok(())
}

/// A capability added to the event table reaches the notification its name
/// states: the permission and compaction families have their own handlers.
#[test]
fn test_plugin_events_new_capabilities_reach_their_handler_commands() -> Result<()> {
    // -- Setup & Fixtures
    let expected = [
        (
            PluginCapability::OnPermissionDecisionTimedOut,
            (
                LifecycleEvent::PermissionDecisionTimedOut,
                "on_permission_decision_timed_out",
            ),
        ),
        (
            PluginCapability::OnCompactionFailed,
            (LifecycleEvent::CompactionFailed, "on_compaction_failed"),
        ),
        (
            PluginCapability::OnModelSwitched,
            (LifecycleEvent::ModelSwitched, "on_model_switched"),
        ),
    ];

    // -- Exec & Check
    for (capability, (event, command)) in expected {
        let subscribed = LifecycleEvent::subscribed(capability)
            .ok_or("a lifecycle capability must subscribe to an event")?;
        assert_eq!(
            subscribed, event,
            "{capability:?} must subscribe to {event:?}"
        );
        assert_eq!(
            subscribed.command(),
            command,
            "{capability:?} must name its own wire name as the handler"
        );
    }
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The directory `path` names, as the handler's context carries it.
fn directory_of(path: &Path) -> Result<String> {
    let directory = path
        .parent()
        .ok_or_else(|| format!("{} must name a file in a directory", path.display()))?;
    Ok(directory.to_string_lossy().into_owned())
}

// endregion: --- Test Support
