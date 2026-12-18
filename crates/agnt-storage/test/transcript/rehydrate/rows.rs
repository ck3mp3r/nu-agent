//! The row-kind projection: each block a row carries as the record it was
//! folded from.

use super::support::*;
use super::*;

use crate::transcript::TranscriptStamp;
use agnt_kernel::{ErrorRecord, PromptRecord, PromptStamps, ToolErrorKind, ToolOutcome};

// region:    --- Tests

/// A prompt row is the prompt record it was folded from, carrying the footer
/// facts the row kept.
#[test]
fn test_transcript_rehydrate_prompt_is_the_user_record_with_its_stamp() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![record(
        0,
        TranscriptRow::User {
            content: "what the user asked".to_owned(),
            stamp: Some(TranscriptStamp {
                millis: 1_790_974_800_213,
                model: Some("anthropic/claude-sonnet-4-5".to_owned()),
                agent: Some("architect".to_owned()),
            }),
        },
    )];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        log,
        vec![
            SessionRecord::Prompt(PromptRecord {
                text: "what the user asked".to_owned(),
                stamps: PromptStamps {
                    millis: Some(1_790_974_800_213),
                    model: Some("anthropic/claude-sonnet-4-5".to_owned()),
                    agent: Some("architect".to_owned()),
                },
                task_id: None,
            }),
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 }),
        ],
        "one user row SHALL project to its one prompt, and close the turn it opens"
    );
    Ok(())
}

/// A row that kept no stamp carries no footer fact: a replayed prompt belongs to
/// no live dispatch.
#[test]
fn test_transcript_rehydrate_prompt_without_a_stamp_carries_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![record(
        0,
        TranscriptRow::User {
            content: "a replayed prompt".to_owned(),
            stamp: None,
        },
    )];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    let Some(SessionRecord::Prompt(prompt)) = log.first() else {
        return Err("the row projects a prompt".into());
    };
    assert_eq!(prompt.stamps, PromptStamps::default());
    assert_eq!(prompt.task_id, None, "a replayed prompt owns no task");
    Ok(())
}

/// An answer row is one completion call carrying the whole text: its start, one
/// delta holding it, and a completion with no totals.
#[test]
fn test_transcript_rehydrate_answer_is_one_completion_call() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![record(
        0,
        TranscriptRow::Assistant {
            content: "the reply".to_owned(),
        },
    )];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        log_kinds(&log),
        vec!["started", "chunk", "completed", "turn"],
        "one text block SHALL be one call: {log:?}"
    );
    assert_eq!(deltas(&log), vec!["the reply"]);
    Ok(())
}

/// A reasoning row is one completion call carrying the settled block, and a
/// withheld block keeps its flag and no text.
#[test]
fn test_transcript_rehydrate_reasoning_keeps_the_withheld_flag() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![
        record(
            0,
            TranscriptRow::Reasoning {
                text: "why".to_owned(),
                redacted: false,
            },
        ),
        record(
            1,
            TranscriptRow::Reasoning {
                text: String::new(),
                redacted: true,
            },
        ),
    ];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        reasons(&log),
        vec![(Some("why"), false), (None, true)],
        "a withheld block carries its flag and no text: {log:?}"
    );
    Ok(())
}

/// A call row is the call dispatched and the completion it settled with, and the
/// call's key is derived from the name and the arguments the row kept.
#[test]
fn test_transcript_rehydrate_call_is_the_started_and_completed_pair() -> Result<()> {
    // -- Setup & Fixtures
    let arguments = "{\"path\":\"a.txt\"}";
    let rows = vec![record(
        0,
        TranscriptRow::Tool {
            call_id: format!("read\n{arguments}"),
            name: "read".to_owned(),
            executed_name: Some("read".to_owned()),
            arguments: Some(arguments.to_owned()),
            result: Some("the file's text".to_owned()),
            success: Some(true),
            status: Some(ToolCallStatus::Success),
            error_kind: None,
        },
    )];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        log_kinds(&log),
        vec!["tool_started", "tool_completed", "turn"],
        "one call SHALL be one dispatch and one completion: {log:?}"
    );
    let call = started_calls(&log)
        .first()
        .copied()
        .ok_or("the call is dispatched")?;
    assert_eq!(call.name.0, "read");
    assert_eq!(call.arguments, arguments);
    assert_eq!(
        call.id().as_str(),
        format!("read\n{arguments}"),
        "the row's key SHALL be the key the call derives"
    );
    assert_eq!(
        outcomes(&log),
        vec![&ToolOutcome::Success {
            text: "the file's text".to_owned(),
        }]
    );
    Ok(())
}

/// A row's recorded disposition decides the outcome, and a row that recorded no
/// verdict keeps the failure the rule names.
#[test]
fn test_transcript_rehydrate_a_row_without_a_verdict_is_a_failure() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![
        record(
            0,
            TranscriptRow::Tool {
                call_id: "nu\n{}".to_owned(),
                name: "nu".to_owned(),
                executed_name: None,
                arguments: Some("{}".to_owned()),
                result: Some("it broke".to_owned()),
                success: Some(false),
                status: None,
                error_kind: None,
            },
        ),
        record(
            1,
            TranscriptRow::Tool {
                call_id: "nu\n".to_owned(),
                name: "nu".to_owned(),
                executed_name: None,
                arguments: None,
                result: None,
                success: None,
                status: None,
                error_kind: None,
            },
        ),
    ];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    let failure = |text: &str| ToolOutcome::Failed {
        text: text.to_owned(),
        error: ErrorRecord::new(ToolErrorKind::Other, ""),
    };
    assert_eq!(
        outcomes(&log),
        vec![&failure("it broke"), &failure("")],
        "a row that recorded no disposition SHALL replay as the failure rule: {log:?}"
    );
    Ok(())
}

/// A row that recorded the failure's classification replays that kind, and the
/// sentence the store kept beside it: the result text the row carries.
#[test]
fn test_transcript_rehydrate_a_failed_row_keeps_its_classification() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![record(
        0,
        TranscriptRow::Tool {
            call_id: "nu\n{}".to_owned(),
            name: "nu".to_owned(),
            executed_name: Some("nu".to_owned()),
            arguments: Some("{}".to_owned()),
            result: Some("the command timed out".to_owned()),
            success: Some(false),
            status: Some(ToolCallStatus::Failed),
            error_kind: Some("timeout".to_owned()),
        },
    )];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        outcomes(&log),
        vec![&ToolOutcome::Failed {
            text: "the command timed out".to_owned(),
            error: ErrorRecord::new(ToolErrorKind::Timeout, "the command timed out"),
        }],
        "the row's recorded classification SHALL replay with its sentence: {log:?}"
    );
    Ok(())
}

/// A row written before the classification column existed, and a name this build
/// cannot read, both replay the fallback their disposition names and state no
/// sentence of their own.
#[test]
fn test_transcript_rehydrate_an_unrecorded_classification_keeps_the_fallback() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![
        record(
            0,
            TranscriptRow::Tool {
                call_id: "nu\n{}".to_owned(),
                name: "nu".to_owned(),
                executed_name: Some("nu".to_owned()),
                arguments: Some("{}".to_owned()),
                result: Some("it broke".to_owned()),
                success: Some(false),
                status: Some(ToolCallStatus::Failed),
                error_kind: None,
            },
        ),
        record(
            1,
            TranscriptRow::Tool {
                call_id: "nu\n".to_owned(),
                name: "nu".to_owned(),
                executed_name: None,
                arguments: None,
                result: Some("it broke again".to_owned()),
                success: None,
                status: Some(ToolCallStatus::Failed),
                error_kind: Some("a name no build states".to_owned()),
            },
        ),
    ];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    let fallback = |text: &str| ToolOutcome::Failed {
        text: text.to_owned(),
        error: ErrorRecord::new(ToolErrorKind::Other, ""),
    };
    assert_eq!(
        outcomes(&log),
        vec![&fallback("it broke"), &fallback("it broke again")],
        "an unrecorded classification SHALL keep the fallback: {log:?}"
    );
    Ok(())
}

/// The blocks that carry no turn of their own: a compaction summary and a system
/// line.
#[test]
fn test_transcript_rehydrate_compaction_and_system_are_their_own_records() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![
        record(
            0,
            TranscriptRow::Compaction {
                content: "the summary".to_owned(),
            },
        ),
        record(
            1,
            TranscriptRow::System {
                content: "a note".to_owned(),
            },
        ),
    ];

    // -- Exec
    let log = rows.as_slice().record_log(&HashMap::new());

    // -- Check
    assert_eq!(
        log_kinds(&log),
        vec!["compaction", "notice", "turn"],
        "the summary and the note keep their own records: {log:?}"
    );
    assert_eq!(summaries(&log), vec!["the summary"]);
    Ok(())
}

// endregion: --- Tests
