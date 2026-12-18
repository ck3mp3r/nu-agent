//! The fold matrix, part two: the tool card and the gate's preview.

use agnt_kernel::{AutoResolution, ToolCall, ToolSource};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::Display;
use agnt_render::transcript::renderer::ItemStatus;

use super::support::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The rows a display projects, each as its spans' text.
fn preview_rows(display: &Display) -> Vec<String> {
    display
        .project_lines()
        .iter()
        .map(|line| line.spans.iter().map(|span| span.text.as_str()).collect())
        .collect()
}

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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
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

// region:    --- Preview door

/// WHEN a `nu` call starts and no gate beat carded it, THEN the fold SHALL draw the
/// command its own arguments name: the card rides the gate's door, so a pending
/// call and a replayed one draw the same block.
#[test]
fn test_transcript_view_fold_nu_card_rides_the_door_at_start() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call("ls | sort");
    let records = [tool_started(&call)];

    // -- Exec
    let fold = fold_records_in(std::path::Path::new("."), &records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
        return Err("the call must be a tool entry".into());
    };
    let preview = tool.preview.as_ref().ok_or("the command is the card")?;
    assert!(
        preview_rows(preview)
            .iter()
            .any(|row| row.contains("ls | sort")),
        "the card carries the command: {:?}",
        preview_rows(preview)
    );
    Ok(())
}

/// WHEN the `nu` call settles, THEN the card it drew while pending SHALL persist:
/// a `nu` result body is none, so the block the reader sees is the command.
#[test]
fn test_transcript_view_fold_nu_card_persists_after_the_settle() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call("ls | sort");
    let records = [
        tool_started(&call),
        tool_completed(&call, succeeded("a.rs\nb.rs"), Some(12)),
    ];

    // -- Exec
    let fold = fold_records_in(std::path::Path::new("."), &records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
        return Err("the call must be a tool entry".into());
    };
    let display = tool.display().ok_or("the card outlives the settle")?;
    assert!(
        preview_rows(display)
            .iter()
            .any(|row| row.contains("ls | sort")),
        "the settled block is the command: {:?}",
        preview_rows(display)
    );
    Ok(())
}

/// WHEN the gate beat names the card's content, THEN it SHALL outrank the answer the
/// door derives for the same call: the producer's content is the row.
#[test]
fn test_transcript_view_fold_the_gate_beat_outranks_the_door() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call("ls | sort");
    let records = [
        tool_started(&call),
        permission_requested(&call, true, Some("the gate's own command")),
    ];

    // -- Exec
    let fold = fold_records_in(std::path::Path::new("."), &records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
        return Err("the call must be a tool entry".into());
    };
    let rows = tool.preview.as_ref().map(preview_rows).unwrap_or_default();
    assert!(
        rows.iter()
            .any(|row| row.contains("the gate's own command")),
        "the gate's content is the card: {rows:?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("ls | sort")),
        "the door's answer does not overwrite the gate's: {rows:?}"
    );
    Ok(())
}

/// WHEN a `nu` call names no command, THEN the door SHALL answer no card: the card
/// is the command, and an empty one draws nothing.
#[test]
fn test_transcript_view_fold_nu_without_a_command_draws_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = nu_call("");
    let records = [tool_started(&call)];

    // -- Exec
    let fold = fold_records_in(std::path::Path::new("."), &records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(tool.preview.is_none(), "no command, no card");
    Ok(())
}

/// WHEN a replay's gate beat carries no content, THEN the fold SHALL draw no card,
/// even where the door could plan one: the absence is the producer's answer, and a
/// replayed `edit` plans no diff.
#[test]
fn test_transcript_view_fold_a_replayed_edit_draws_no_card() -> Result<()> {
    // -- Setup & Fixtures: a directory of this test's own, holding the file the call
    // names, so the door WOULD plan a diff if it were consulted.
    let base = std::env::temp_dir().join(format!("agnt-tty-fold-{}", std::process::id()));
    std::fs::create_dir_all(base.join("src"))?;
    std::fs::write(base.join("src/render.rs"), "let a = 1;\n")?;
    let call = ToolCall::new(
        "edit",
        ToolSource::Builtin,
        r#"{"path":"src/render.rs","operation":{"type":"search_replace","search":"let a = 1;","replacement":"let a = 2;"}}"#,
    );
    let records = [tool_started(&call), permission_requested(&call, true, None)];
    // The fixture is one the door WOULD card: the file is there and its plan exists,
    // so only the gate beat's presence can keep the card off the entry.
    assert!(
        agnt_runtime::tools::handler::pre_authorize_from_call_arguments(
            "edit",
            &call.arguments,
            &base
        )
        .is_some(),
        "the fixture's file is one the door can plan against"
    );

    // -- Exec
    let fold = fold_records_in(&base, &records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(
        tool.preview.is_none(),
        "the replay's gate beat answered none, and the beat outranks the door"
    );
    std::fs::remove_dir_all(&base)?;
    Ok(())
}

/// WHEN a policy allowed a plugin call without running its render, THEN the fold
/// SHALL draw no card: no producer ran one, and an open-set call has none to derive.
#[test]
fn test_transcript_view_fold_plugin_auto_allowed_draws_no_card() -> Result<()> {
    // -- Setup & Fixtures
    let call = plugin_call();
    let records = [
        tool_started(&call),
        auto_resolved(AutoResolution::Allow, Some(call.id()), false, None),
    ];

    // -- Exec
    let fold = fold_records_in(std::path::Path::new("."), &records);

    // -- Check
    let entries = fold.manager().entries().cloned().collect::<Vec<_>>();
    let Some(TranscriptEntry::Tool(tool)) = entries.first() else {
        return Err("the call must be a tool entry".into());
    };
    assert!(tool.preview.is_none(), "no producer render, no card");
    Ok(())
}

// endregion: --- Preview door
