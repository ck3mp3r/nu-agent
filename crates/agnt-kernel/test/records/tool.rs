//! Tool narration contracts: the call window bracket and its dispositions.

use std::str::FromStr;

use crate::bus::Stream;
use crate::records::{
    ErrorRecord, SessionRecord, ToolCall, ToolErrorKind, ToolOutcome, ToolRecord, ToolStatus,
    TurnRecord,
};

use crate::test_support::Result;

/// The tool windows of a turn: each dispatched call narrates `Started` then
/// exactly one `Completed`, in stream order, correlated by the derived call
/// id — the anchor consumers key on, never rendered text.
#[tokio::test]
async fn test_records_tool_windows_narrate_started_then_completed_per_call() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let mut rx = stream.subscribe();
    let first = ToolCall::new(
        "nu__shell",
        crate::ToolSource::Builtin,
        r#"{"command":"ls"}"#,
    );
    let second = ToolCall::new(
        "fs__read",
        crate::ToolSource::Builtin,
        r#"{"path":"a.txt"}"#,
    );
    assert_ne!(
        first.id(),
        second.id(),
        "distinct calls must key distinctly"
    );

    // -- Exec
    stream
        .publish(SessionRecord::Tool(ToolRecord::Started {
            call: first.clone(),
        }))
        .map_err(|e| format!("publish tool started a: {e:?}"))?;
    stream
        .publish(SessionRecord::Tool(ToolRecord::Completed {
            call: first.clone(),
            outcome: ToolOutcome::Success {
                text: "a.txt".to_string(),
            },
            elapsed_millis: Some(12),
        }))
        .map_err(|e| format!("publish tool completed a: {e:?}"))?;
    stream
        .publish(SessionRecord::Tool(ToolRecord::Started {
            call: second.clone(),
        }))
        .map_err(|e| format!("publish tool started b: {e:?}"))?;
    stream
        .publish(SessionRecord::Tool(ToolRecord::Completed {
            call: second.clone(),
            outcome: ToolOutcome::Failed {
                text: String::new(),
                error: ErrorRecord {
                    kind: ToolErrorKind::NotFound,
                    message: "no such file".to_string(),
                    details: None,
                },
            },
            elapsed_millis: Some(34),
        }))
        .map_err(|e| format!("publish tool completed b: {e:?}"))?;
    stream
        .publish(SessionRecord::Turn(TurnRecord::Completed {
            duration_ms: 9,
        }))
        .map_err(|e| format!("publish turn: {e:?}"))?;
    drop(stream);

    // -- Check
    let mut tags: Vec<&str> = Vec::new();
    let mut completed: Vec<(crate::records::ToolCallId, ToolStatus)> = Vec::new();
    loop {
        match rx.recv().await {
            Ok(record) => match &record {
                SessionRecord::Tool(ToolRecord::Started { .. }) => tags.push("tool_started"),
                SessionRecord::Tool(ToolRecord::Completed { call, outcome, .. }) => {
                    tags.push("tool_completed");
                    completed.push((call.id().clone(), outcome.status()));
                }
                SessionRecord::Inference(_) => tags.push("inference"),
                SessionRecord::Turn(TurnRecord::Completed { .. }) => tags.push("turn"),
                SessionRecord::A2aTask(_) => tags.push("a2a_task"),
                SessionRecord::Permission(_) => tags.push("permission"),
                SessionRecord::Prompt(_) => tags.push("prompt"),
                SessionRecord::Notice(_) => tags.push("notice"),
                SessionRecord::Compaction(_) => tags.push("compaction"),
                SessionRecord::Session(_) => tags.push("session"),
            },
            Err(crate::bus::ReceiveError::Closed) => break,
            Err(crate::bus::ReceiveError::Lagged(_)) => {
                panic!("under capacity, lag is a contract violation")
            }
        }
    }
    assert_eq!(
        tags,
        [
            "tool_started",
            "tool_completed",
            "tool_started",
            "tool_completed",
            "turn"
        ],
        "each call brackets as started then completed, in stream order"
    );
    assert_eq!(
        completed,
        vec![
            (first.id().clone(), ToolStatus::Success),
            (second.id().clone(), ToolStatus::Failed)
        ],
        "the completed records carry the call id and the enumerated disposition"
    );
    Ok(())
}

/// A permission-denied call still narrates the pair and settles as the
/// enumerated `Cancelled` disposition; the denial reason is content, not a
/// status.
#[tokio::test]
async fn test_records_denied_call_settles_cancelled_without_running() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let mut rx = stream.subscribe();
    let call = ToolCall::new(
        "nu__shell",
        crate::ToolSource::Builtin,
        r#"{"command":"rm -rf /"}"#,
    );

    // -- Exec
    stream
        .publish(SessionRecord::Tool(ToolRecord::Started {
            call: call.clone(),
        }))
        .map_err(|e| format!("publish tool started: {e:?}"))?;
    stream
        .publish(SessionRecord::Tool(ToolRecord::Completed {
            call: call.clone(),
            outcome: ToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord {
                    kind: ToolErrorKind::Denied,
                    message: "denied by policy".to_string(),
                    details: None,
                },
            },
            elapsed_millis: Some(7),
        }))
        .map_err(|e| format!("publish tool completed: {e:?}"))?;
    stream
        .publish(SessionRecord::Turn(TurnRecord::Completed {
            duration_ms: 3,
        }))
        .map_err(|e| format!("publish turn: {e:?}"))?;
    drop(stream);

    // -- Check
    let mut tags: Vec<&str> = Vec::new();
    let mut denied: Vec<(ToolStatus, Option<String>)> = Vec::new();
    loop {
        match rx.recv().await {
            Ok(record) => match &record {
                SessionRecord::Tool(ToolRecord::Started { .. }) => tags.push("tool_started"),
                SessionRecord::Tool(ToolRecord::Completed { outcome, .. }) => {
                    tags.push("tool_completed");
                    denied.push((
                        outcome.status(),
                        outcome.error().map(|error| error.message.clone()),
                    ));
                }
                SessionRecord::Inference(_) => tags.push("inference"),
                SessionRecord::Turn(TurnRecord::Completed { .. }) => tags.push("turn"),
                SessionRecord::A2aTask(_) => tags.push("a2a_task"),
                SessionRecord::Permission(_) => tags.push("permission"),
                SessionRecord::Prompt(_) => tags.push("prompt"),
                SessionRecord::Notice(_) => tags.push("notice"),
                SessionRecord::Compaction(_) => tags.push("compaction"),
                SessionRecord::Session(_) => tags.push("session"),
            },
            Err(crate::bus::ReceiveError::Closed) => break,
            Err(crate::bus::ReceiveError::Lagged(_)) => {
                panic!("under capacity, lag is a contract violation")
            }
        }
    }
    assert_eq!(
        tags,
        ["tool_started", "tool_completed", "turn"],
        "a denied call still narrates its full pair before the turn closes"
    );
    assert_eq!(
        denied,
        vec![(ToolStatus::Cancelled, Some("denied by policy".to_string()))],
        "denial settles as the enumerated disposition; the reason is content"
    );
    Ok(())
}

/// THE `ToolErrorKind` wire table SHALL name every classification once: `as_str`
/// answers the stable name, and `from_str` reads that same name back as the same
/// kind, so a live record and a replayed one cannot disagree.
#[test]
fn test_records_tool_error_kind_wire_names_round_trip() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (ToolErrorKind::InvalidArgs, "invalid_args"),
        (ToolErrorKind::Timeout, "timeout"),
        (ToolErrorKind::Cancelled, "cancelled"),
        (ToolErrorKind::NotFound, "not_found"),
        (ToolErrorKind::PermissionDenied, "permission_denied"),
        (ToolErrorKind::RateLimited, "rate_limited"),
        (ToolErrorKind::Provider, "provider"),
        (ToolErrorKind::Network, "network"),
        (ToolErrorKind::Other, "other"),
        (ToolErrorKind::ToolResultError, "tool_result_error"),
        (ToolErrorKind::Denied, "denied"),
    ];

    // -- Exec & Check
    for (kind, name) in cases {
        assert_eq!(kind.as_str(), name, "as_str for {kind:?}");
        assert_eq!(
            ToolErrorKind::from_str(name),
            Ok(kind),
            "from_str must read '{name}' back as {kind:?}"
        );
    }
    Ok(())
}
