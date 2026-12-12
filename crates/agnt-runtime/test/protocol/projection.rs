//! The snapshot projection: the record log a persisted session replays as.
//!
//! The projection is the one bridge between the store's snapshot list and the
//! stream's vocabulary. A tool row's stored result is the call's one content
//! face: it rides the completion as the text the model received, and the drawer
//! derives its body from it.

use crate::protocol::contracts::{UiMessageSnapshot, project_snapshots};
use crate::protocol::events::{
    CompactionRecord, NoticeKind, NoticeRecord, PermissionRecord, RequestId, SessionRecord,
    ToolCall, ToolRecord, TurnRecord,
};
use crate::session::tool_status::ToolStatus;
use agnt_kernel::ToolSource;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// -- Test Support

/// One persisted tool row: the call as data, the result the store recorded, and
/// the verdict the store recorded beside it.
fn tool_row(
    name: &str,
    arguments: &str,
    result: Option<&str>,
    success: Option<bool>,
) -> UiMessageSnapshot {
    UiMessageSnapshot::new("tool", String::new())
        .with_tool_name(name.to_string())
        .with_tool_details(
            Some(arguments.to_string()),
            result.map(str::to_string),
            success,
        )
}

/// WHEN a tool snapshot carries a stored result, THE projection SHALL carry it
/// into the completion's `ToolOutcome` as the one content face, the text the
/// model received; a result-less call SHALL keep the empty outcome and its
/// stored verdict; a display row SHALL contribute nothing; and each replayed
/// turn SHALL close with exactly one `TurnRecord::Completed`.
#[test]
fn test_protocol_projection_tool_row_carries_its_result_into_the_outcome() -> Result<()> {
    // -- Setup & Fixtures: two replayed turns, one call each, plus a display row.
    let edit_result = r#"{"path":"a.rs","diff":"--- a\n+++ b\n"}"#;
    let messages = vec![
        UiMessageSnapshot::new("user", "first question"),
        tool_row("edit", r#"{"path":"a.rs"}"#, Some(edit_result), Some(true)),
        UiMessageSnapshot::new("tool_display", "ignored"),
        UiMessageSnapshot::new("user", "second question"),
        tool_row("nu", r#"{"command":"ls"}"#, None, Some(false)),
    ];

    // -- Exec
    let (records, _total) = project_snapshots(messages);

    // -- Check: one start and one completion per call; the display row names no
    // call and contributes no record.
    let outcomes: Vec<&agnt_kernel::ToolOutcome> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Completed { outcome, .. }) => Some(outcome),
            _ => None,
        })
        .collect();
    assert_eq!(outcomes.len(), 2, "one completion per replayed call");

    // -- Check: the stored result rides the outcome as the one content face,
    // the text the model received.
    let edit = outcomes.first().ok_or("should have the edit outcome")?;
    assert_eq!(edit.text(), edit_result);
    assert_eq!(edit.status(), ToolStatus::Success);

    // -- Check: a result-less call keeps today's empty outcome and its stored
    // verdict.
    let nu = outcomes.get(1).ok_or("should have the nu outcome")?;
    assert_eq!(nu.text(), "", "no result, no text");
    assert_eq!(nu.status(), ToolStatus::Failed, "the stored verdict");

    // -- Check: the boundary evidence — one at-rest marker per replayed turn.
    let boundaries = records
        .iter()
        .filter(|record| matches!(record, SessionRecord::Turn(TurnRecord::Completed { .. })))
        .count();
    assert_eq!(boundaries, 2, "one boundary per replayed turn");
    Ok(())
}

/// WHEN a compaction snapshot projects, THE projection SHALL answer one
/// `Completed` record whose `source` is `None` and whose `summary` is the
/// snapshot text verbatim: the store persists the summary, not where the sweep
/// came from.
#[test]
fn test_protocol_projection_compaction_snapshot_names_no_source() -> Result<()> {
    // -- Setup & Fixtures: one replayed turn that ended in a compaction.
    let summary_text = "## Summary\n- the parser rewrite\n- the lexer follow-up";
    let messages = vec![
        UiMessageSnapshot::new("user", "rewrite the parser"),
        UiMessageSnapshot::new("compaction", summary_text),
    ];

    // -- Exec
    let (records, _total) = project_snapshots(messages);

    // -- Check: one compaction record, and it names no source.
    let compactions: Vec<&CompactionRecord> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Compaction(record) => Some(record),
            _ => None,
        })
        .collect();
    assert_eq!(compactions.len(), 1, "one record per replayed compaction");
    let Some(CompactionRecord::Completed { source, summary }) = compactions.first().copied() else {
        return Err("should be a completed compaction".into());
    };

    // -- Check: the snapshot names no source, and its text passes on verbatim.
    assert_eq!(*source, None, "the store carries no source");
    assert_eq!(
        summary.as_str(),
        summary_text,
        "the summary passes on verbatim"
    );
    Ok(())
}

/// WHEN a persisted system line projects, THE record SHALL carry
/// `NoticeKind::System` — a footer warning is transient and never persisted, so
/// the projection SHALL stamp no warning — and an empty system line SHALL
/// contribute no record.
#[test]
fn test_protocol_projection_system_line_is_a_system_notice() -> Result<()> {
    // -- Setup & Fixtures: one replayed turn carrying a system line and one
    // blank system line.
    let messages = vec![
        UiMessageSnapshot::new("user", "resume this"),
        UiMessageSnapshot::new("system", "context restored"),
        UiMessageSnapshot::new("system", "   "),
    ];

    // -- Exec
    let (records, _total) = project_snapshots(messages);

    // -- Check: exactly one notice — the non-blank line — typed System.
    let notices: Vec<&NoticeRecord> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Notice(notice) => Some(notice),
            _ => None,
        })
        .collect();
    assert_eq!(
        notices.len(),
        1,
        "only the non-blank system line projects: {notices:?}"
    );
    let notice = notices.first().ok_or("should have the system notice")?;
    assert_eq!(
        notice.kind,
        NoticeKind::System,
        "a persisted system line is transcript content, not a footer warning"
    );
    assert_eq!(notice.text, "context restored");
    Ok(())
}

/// WHEN a tool snapshot carries gate data, THE projection SHALL emit the
/// permission record between that call's start and its completion, and SHALL
/// produce today's output unchanged for a snapshot that carries none.
#[test]
fn test_protocol_projection_gate_record_rides_between_the_pair() -> Result<()> {
    // -- Setup & Fixtures: two calls, the first gated and the second not.
    let arguments = r#"{"command":"ls"}"#;
    let gate = PermissionRecord::Requested {
        request_id: RequestId::from_minted("perm-0000000000000001"),
        call: ToolCall::new("nu", ToolSource::Builtin, arguments),
        rule_identity: "tool:nu".to_string(),
        scope: "tool".to_string(),
        pattern: "nu".to_string(),
        target_field: None,
        mode: Some("ask".to_string()),
        summary: "ls".to_string(),
        shows_preview: true,
        preview: Some("ls".to_string()),
    };
    let mut gated = tool_row("nu", arguments, None, Some(true));
    gated.gate = Some(gate.clone());
    let messages = vec![
        UiMessageSnapshot::new("user", "first question"),
        gated,
        tool_row("read_file", r#"{"path":"a.txt"}"#, Some("a"), Some(true)),
    ];

    // -- Exec
    let (records, _total) = project_snapshots(messages);

    // -- Check: the gated call's three records are the start, the gate and the
    // completion, in that order; the ungated call keeps the pair alone.
    let kinds: Vec<&str> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Tool(ToolRecord::Started { .. }) => Some("started"),
            SessionRecord::Tool(ToolRecord::Completed { .. }) => Some("completed"),
            SessionRecord::Permission(_) => Some("gate"),
            _ => None,
        })
        .collect();
    assert_eq!(
        kinds,
        ["started", "gate", "completed", "started", "completed"],
        "the gate rides between its call's start and its completion"
    );
    let emitted = records.iter().find_map(|record| match record {
        SessionRecord::Permission(record) => Some(record),
        _ => None,
    });
    assert_eq!(
        emitted,
        Some(&gate),
        "the record is the one the snapshot carried"
    );

    // -- Check: the store keeps rows, not timing, so a replayed completion
    // carries no measure and a replayed rail keeps its bound-only line.
    for record in &records {
        if let SessionRecord::Tool(ToolRecord::Completed { elapsed_millis, .. }) = record {
            assert!(
                elapsed_millis.is_none(),
                "a replayed settle carries no elapsed measure"
            );
        }
    }
    Ok(())
}

/// WHEN a snapshot carries a stored thinking block, THE projection SHALL emit a
/// replayed `ReasoningSettled` under the call's own inference id, with no
/// elapsed measure; a reasoning-only snapshot SHALL still project rather than be
/// dropped for its empty text.
#[test]
fn test_protocol_projection_replays_a_thinking_block_without_its_timing() -> Result<()> {
    // -- Setup & Fixtures: a thinking-only block, then its answer.
    let messages = vec![
        UiMessageSnapshot::new("user", "think about it"),
        UiMessageSnapshot::new("assistant", String::new())
            .with_reasoning("first thought\nsecond thought", false),
        UiMessageSnapshot::new("assistant", "the answer"),
    ];

    // -- Exec
    let (records, _total) = project_snapshots(messages);

    // -- Check: the reasoning-only snapshot still projects its rail.
    let settled: Vec<(
        &agnt_kernel::InferenceId,
        &Option<String>,
        bool,
        Option<u64>,
    )> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Inference(agnt_kernel::InferenceRecord::ReasoningSettled {
                inference,
                thinking,
                redacted,
                elapsed_millis,
            }) => Some((inference, thinking, *redacted, *elapsed_millis)),
            _ => None,
        })
        .collect();
    assert_eq!(settled.len(), 1, "one rail per stored block: {settled:?}");
    let (inference, thinking, redacted, elapsed) = settled[0];
    assert_eq!(thinking.as_deref(), Some("first thought\nsecond thought"));
    assert!(!redacted);
    assert_eq!(elapsed, None, "the store keeps no timing");

    // -- Check: the settle rides the call's own id, ahead of the answer chunk.
    let call: Vec<&str> = records
        .iter()
        .filter_map(|record| match record {
            SessionRecord::Inference(agnt_kernel::InferenceRecord::Started { inference: id })
                if id == inference =>
            {
                Some("started")
            }
            SessionRecord::Inference(agnt_kernel::InferenceRecord::ReasoningSettled {
                inference: id,
                ..
            }) if id == inference => Some("settled"),
            SessionRecord::Inference(agnt_kernel::InferenceRecord::Chunk {
                inference: id, ..
            }) if id == inference => Some("chunk"),
            _ => None,
        })
        .collect();
    assert_eq!(
        call,
        ["started", "settled"],
        "the settle rides the reasoning-only call, which streams no answer text"
    );
    Ok(())
}
