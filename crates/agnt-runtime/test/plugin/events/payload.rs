//! The payload a lifecycle handler reads: the event's own raw data, as the
//! record the bus carried it in holds it.
//!
//! The tool and turn test drives a real script on a session engine, so its
//! assertions read exactly the record a plugin's command receives. The
//! compaction test asserts the record the seam builds, which is the mapping
//! itself.

// region:    --- Modules

use std::path::Path;
use std::time::Duration;

use agnt_kernel::bus::LifecycleEvent as SessionEvent;
use agnt_kernel::records::{
    CompactionSource, InferenceRecord, SessionRecord, ToolCall, ToolRecord, ToolSource, Usage,
};
use nu_protocol::Signals;
use serde_json::{Value, json};

use super::{LifecycleContext, LifecycleEvent, LifecycleHandlers, ScriptLifecycleHandler};
use crate::plugin::observer::{TurnFold, dispatch_timestamp, session_event, stream_event};
use crate::plugin::{EmbeddedEngine, HostServices};

// endregion: --- Modules

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN a tool call and a turn are dispatched, THE payload a handler reads SHALL
/// carry the record's own raw arguments and the counts folded from that turn's
/// stream records, never a rendered label.
#[tokio::test]
async fn test_plugin_events_payload_carries_the_tool_and_turn_data() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;
    engine
        .eval_script(
            "def on_tool_started [context] { $context.payload | to json | save --force ($context.cwd | path join 'tool.json') }\n\
             def on_turn_completed [context] { $context.payload | to json | save --force ($context.cwd | path join 'turn.json') }",
        )
        .await?;
    let handler = |engine: EmbeddedEngine| ScriptLifecycleHandler {
        plugin: "journal".to_string(),
        engine,
        timeout: Duration::from_secs(10),
    };
    let handlers = LifecycleHandlers::new([
        (LifecycleEvent::ToolStarted, handler(engine.clone())),
        (LifecycleEvent::TurnCompleted, handler(engine)),
    ]);
    let mut context = LifecycleContext {
        cwd: temp.path().to_string_lossy().into_owned(),
        ..LifecycleContext::default()
    };
    let mut turn = TurnFold::default();
    let call = ToolCall::new("nu", ToolSource::Builtin, r#"{"script":"ls"}"#);

    // -- Exec
    assert_eq!(
        session_event(
            SessionEvent::TurnStarted {
                prompt: "list the files".to_string(),
                task_id: Some("task-7".to_string()),
            },
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::TurnStarted),
        "a turn's start begins the fold"
    );
    assert_eq!(context.payload, json!({ "task_id": "task-7" }));

    assert_eq!(
        stream_event(
            &SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::ToolStarted)
    );
    context.timestamp = dispatch_timestamp();
    handlers
        .dispatch(LifecycleEvent::ToolStarted, &context)
        .await;

    assert_eq!(
        stream_event(
            &SessionRecord::Inference(InferenceRecord::Completed {
                usage: Usage {
                    input_tokens: 11,
                    output_tokens: 5,
                    total_tokens: Some(16),
                    reasoning_tokens: None,
                    cost: Some(0.0025),
                    cost_complete: true,
                },
            }),
            &mut context,
            &mut turn,
        ),
        None,
        "an inference completion folds into the turn; it names no notification"
    );
    assert_eq!(
        session_event(
            SessionEvent::TurnCompleted {
                task_id: Some("task-7".to_string()),
                duration_ms: 1500,
            },
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::TurnCompleted)
    );
    context.timestamp = dispatch_timestamp();
    handlers
        .dispatch(LifecycleEvent::TurnCompleted, &context)
        .await;

    // -- Check
    let tool = read_payload(&temp.path().join("tool.json"))?;
    assert_eq!(tool["name"], json!("nu"));
    assert_eq!(
        tool["source"],
        json!("builtin"),
        "the payload must carry the raw origin, not a label"
    );
    assert_eq!(
        tool["arguments"],
        json!(r#"{"script":"ls"}"#),
        "the payload must carry the raw arguments"
    );
    assert!(
        tool.get("tool").is_none(),
        "no rendered label rides the payload"
    );

    let turn_payload = read_payload(&temp.path().join("turn.json"))?;
    assert_eq!(turn_payload["tool_calls"], json!(1));
    assert_eq!(turn_payload["input_tokens"], json!(11));
    assert_eq!(turn_payload["output_tokens"], json!(5));
    assert_eq!(turn_payload["total_tokens"], json!(16));
    assert_eq!(turn_payload["cost"], json!(0.0025));
    assert_eq!(turn_payload["cost_complete"], json!(true));
    assert_eq!(turn_payload["duration_ms"], json!(1500));
    Ok(())
}

/// WHEN a compaction completes, THE payload SHALL carry the whole summary and the
/// enumerated origin: no truncated preview and no display name.
#[test]
fn test_plugin_events_payload_carries_the_full_compaction_summary() -> Result<()> {
    // -- Setup & Fixtures
    let mut context = LifecycleContext {
        cwd: "/work".to_string(),
        ..LifecycleContext::default()
    };
    let mut turn = TurnFold::default();
    let summary = "the conversation so far ".repeat(12);
    assert!(
        summary.chars().count() > 200,
        "the fixture must exceed the preview bound the old envelope truncated to"
    );

    // -- Exec
    assert_eq!(
        session_event(
            SessionEvent::CompactionCompleted {
                source: CompactionSource::Manual,
                summary: summary.clone(),
            },
            &mut context,
            &mut turn,
        ),
        Some(LifecycleEvent::CompactionCompleted)
    );

    // -- Check
    let record = LifecycleEvent::script_record(&context);
    assert_eq!(
        record["payload"]["summary"],
        json!(summary),
        "the payload must carry the whole summary, never a preview"
    );
    assert_eq!(
        record["payload"]["source"],
        json!("manual"),
        "the payload must carry the raw origin, not the display name"
    );
    assert_eq!(
        LifecycleEvent::script_record(&LifecycleContext::default())["payload"],
        Value::Null,
        "an event with no data of its own carries a null payload"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The payload a handler saved, parsed back.
fn read_payload(path: &Path) -> Result<Value> {
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

// endregion: --- Test Support
