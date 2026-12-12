//! The session-class observer loop: a turn's end reads the fold its own stream
//! records made, and the loop ends on the stop flag or on a closed ring.

// region:    --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agnt_kernel::bus::{
    Dispositions, Lifecycle, LifecycleEvent as SessionEvent, SessionRecord, Stream,
};
use agnt_kernel::records::{InferenceRecord, ToolCall, ToolRecord, ToolSource, TurnRecord, Usage};
use serde_json::json;
use tokio::sync::Notify;

use crate::agent_context::AgentContext;
use crate::plugin::events::{LifecycleEvent, LifecycleHandlers};
use crate::plugin::observer::{ObserverStop, spawn_session};

use super::{ContextProbe, OBSERVER_WAIT, ObserverProbe};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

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
            reasoning_tokens: None,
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
            reasoning_tokens: None,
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

// endregion: --- Tests
