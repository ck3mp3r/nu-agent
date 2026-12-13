//! The fold matrix, part two: the tool card and the gate's preview.

use agnt_kernel::AutoResolution;
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::renderer::ItemStatus;

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tool life

/// WHEN a call starts and completes, THEN it is one entry for its whole life:
/// the completion settles that entry in place.
#[test]
fn test_transcript_view_fold_tool_call_is_one_entry() -> Result<()> {
    // -- Setup & Fixtures
    let call = read_call();
    let records = [
        tool_started(&call),
        tool_completed(&call, succeeded("file contents"), Some(30)),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let entries = fold.entries();
    assert_eq!(entries.len(), 1, "a call never pushes a companion row");
    let TranscriptEntry::Tool(tool) = &entries[0] else {
        return Err("the call must be a tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done);
    assert_eq!(tool.call.id(), call.id());
    assert_eq!(tool.elapsed_millis, Some(30));
    assert!(fold.running().is_none(), "a settled call is not running");
    Ok(())
}

/// WHEN the call has not completed, THEN its entry is the running row.
#[test]
fn test_transcript_view_fold_pending_tool_is_the_running_entry() -> Result<()> {
    // -- Setup & Fixtures
    let call = read_call();
    let records = [tool_started(&call)];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.running() else {
        return Err("the pending call must be the running entry".into());
    };
    assert_eq!(tool.status, ItemStatus::InProgress);
    Ok(())
}

/// WHEN an `edit` succeeds, THEN its result body is the diff the drawer derives
/// from the result text — the record carried no display.
#[test]
fn test_transcript_view_fold_edit_result_body_is_derived() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let diff = "--- a/src/render.rs\n+++ b/src/render.rs\n@@ -1 +1 @@\n-old\n+new\n";
    let records = [
        tool_started(&call),
        tool_completed(&call, succeeded(diff), None),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    let result = tool.result.as_ref().ok_or("the diff is the result body")?;
    let rows: Vec<String> = result
        .project_lines()
        .iter()
        .map(|line| line.spans.iter().map(|s| s.text.as_str()).collect())
        .collect();
    assert!(
        rows.iter().any(|row| row.contains("files=1")),
        "the result body carries the stats row: {rows:?}"
    );
    Ok(())
}

/// WHEN a failed call settles, THEN no result body is drawn: the failure text is
/// the producer's sentence, not a diff.
#[test]
fn test_transcript_view_fold_failed_call_draws_no_body() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let records = [
        tool_started(&call),
        tool_completed(&call, failed("the path is outside the workspace"), None),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Failed);
    assert!(tool.result.is_none(), "a failure draws no diff body");
    Ok(())
}

// endregion: --- Tool life

// region:    --- Gate card

/// WHEN the gate owed a card and flagged it, THEN the pending call's entry
/// carries the card the drawer derives from the call and the producer's text.
#[test]
fn test_transcript_view_fold_permission_card_lands_on_the_call() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let records = [
        tool_started(&call),
        permission_requested(
            &call,
            true,
            Some("--- a/src/render.rs\n+++ b/src/render.rs\n"),
        ),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    let preview = tool.preview.as_ref().ok_or("the card must be set")?;
    assert!(
        !preview.project_lines().is_empty(),
        "the card projects at least one row"
    );
    Ok(())
}

/// WHEN the card arrives before the call it belongs to, THEN it lands when that
/// call starts: the gate lane and the stream lane publish independently.
#[test]
fn test_transcript_view_fold_card_before_its_call_lands_later() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let records = [
        permission_requested(
            &call,
            true,
            Some("--- a/src/render.rs\n+++ b/src/render.rs\n"),
        ),
        tool_started(&call),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(
        tool.preview.is_some(),
        "the early card lands on the entry its call opened"
    );
    Ok(())
}

/// WHEN the gate flagged no card, THEN no preview is drawn: the flag is the
/// whole trigger, and the content may still be absent.
#[test]
fn test_transcript_view_fold_card_without_a_trigger_is_absent() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let records = [
        tool_started(&call),
        permission_requested(
            &call,
            false,
            Some("--- a/src/render.rs\n+++ b/src/render.rs\n"),
        ),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(tool.preview.is_none(), "no trigger, no card");
    Ok(())
}

/// WHEN a policy allowed the call without prompting, THEN the auto-resolved
/// record lands the same card on the call its id names.
#[test]
fn test_transcript_view_fold_auto_resolved_allow_lands_the_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let records = [
        tool_started(&call),
        auto_resolved(
            AutoResolution::Allow,
            Some(call.id()),
            true,
            Some("--- a/src/render.rs\n+++ b/src/render.rs\n"),
        ),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(tool.preview.is_some(), "an allowed call keeps its card");
    Ok(())
}

/// WHEN a policy denied the call, THEN no card is drawn: the card belongs to the
/// call the gate let through.
#[test]
fn test_transcript_view_fold_auto_resolved_deny_draws_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = edit_call();
    let records = [
        tool_started(&call),
        auto_resolved(
            AutoResolution::Deny,
            Some(call.id()),
            true,
            Some("--- a/src/render.rs\n+++ b/src/render.rs\n"),
        ),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(tool.preview.is_none(), "a denied call draws no card");
    Ok(())
}

/// WHEN an open-set call holds a card, THEN its rail is the tool's name alone:
/// the content under it takes the arguments summary's place.
#[test]
fn test_transcript_view_fold_plugin_card_rail_is_the_name() -> Result<()> {
    // -- Setup & Fixtures
    let call = plugin_call();
    let records = [
        tool_started(&call),
        permission_requested(&call, true, Some("two results")),
    ];

    // -- Exec
    let fold = fold_records(&records);

    // -- Check
    let Some(TranscriptEntry::Tool(tool)) = fold.entries().first() else {
        return Err("the call must be a tool entry".into());
    };
    let entry = tool;
    assert_eq!(
        entry.call.identity_rail(true).as_deref(),
        Some("lookup"),
        "the rail carries the identity alone"
    );
    Ok(())
}

// endregion: --- Gate card
