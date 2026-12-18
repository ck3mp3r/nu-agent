//! One tool call's row: the call as the model asked it, carrying the outcome the
//! completion recorded.

use super::support::*;
use super::*;

use agnt_kernel::{ErrorRecord, ToolErrorKind, ToolSource};

// region:    --- Tests

/// The call and its completion fold to one tool row: the call as the model asked
/// it, with the outcome the completion recorded.
#[test]
fn test_transcript_fold_tool_pair_is_one_row_carrying_the_outcome() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new("read_file", ToolSource::Unknown, "{\"path\":\"a.txt\"}");
    let log = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Success {
                text: "the file's text".to_owned(),
            },
            elapsed_millis: Some(12),
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check: the call's one identity, and the outcome the completion carried.
    let expected = vec![record(
        0,
        TranscriptRow::Tool {
            call_id: "read_file\n{\"path\":\"a.txt\"}".to_owned(),
            name: "read_file".to_owned(),
            executed_name: Some("read_file".to_owned()),
            arguments: Some("{\"path\":\"a.txt\"}".to_owned()),
            result: Some("the file's text".to_owned()),
            success: Some(true),
            status: Some(ToolCallStatus::Success),
            error_kind: None,
        },
    )];
    assert_eq!(
        records, expected,
        "the call and its completion SHALL fold to one row"
    );
    Ok(())
}

/// A call that produced no result keeps its arguments and records no result: the
/// row states the disposition alone.
#[test]
fn test_transcript_fold_cancelled_call_carries_no_result() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new("nu", ToolSource::Unknown, "{\"command\":\"ls\"}");
    let log = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord::new(ToolErrorKind::Cancelled, String::new()),
            },
            elapsed_millis: None,
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![record(
        0,
        TranscriptRow::Tool {
            call_id: "nu\n{\"command\":\"ls\"}".to_owned(),
            name: "nu".to_owned(),
            executed_name: None,
            arguments: Some("{\"command\":\"ls\"}".to_owned()),
            result: None,
            success: None,
            status: Some(ToolCallStatus::Cancelled),
            error_kind: Some("cancelled".to_owned()),
        },
    )];
    assert_eq!(
        records, expected,
        "a call with no result SHALL carry its arguments and no result"
    );
    Ok(())
}

/// A failed call keeps the classification its outcome stated, so a reload replays
/// the kind the call settled with instead of the fallback.
#[test]
fn test_transcript_fold_a_failed_call_keeps_its_classification() -> Result<()> {
    // -- Setup & Fixtures
    let call = ToolCall::new("nu", ToolSource::Unknown, "{\"command\":\"ping\"}");
    let log = [
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Failed {
                text: "it timed out".to_owned(),
                error: ErrorRecord::new(ToolErrorKind::Timeout, "it timed out"),
            },
            elapsed_millis: Some(4000),
        }),
    ];

    // -- Exec
    let records = log.transcript_rows(SESSION);

    // -- Check
    let expected = vec![record(
        0,
        TranscriptRow::Tool {
            call_id: "nu\n{\"command\":\"ping\"}".to_owned(),
            name: "nu".to_owned(),
            executed_name: Some("nu".to_owned()),
            arguments: Some("{\"command\":\"ping\"}".to_owned()),
            result: Some("it timed out".to_owned()),
            success: Some(false),
            status: Some(ToolCallStatus::Failed),
            error_kind: Some("timeout".to_owned()),
        },
    )];
    assert_eq!(
        records, expected,
        "the failure's classification SHALL ride the row the outcome folds to"
    );
    Ok(())
}

// endregion: --- Tests
