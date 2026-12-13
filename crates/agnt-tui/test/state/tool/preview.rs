use super::*;

use crate::test_support::{tool_completed, tool_started};

// ---------------------------------------------------------------------------
// Tool preview dispatch
// ---------------------------------------------------------------------------

/// A row's fold outcome, comparable byte for byte: its status, the text its
/// preview slot draws, and the text its result body draws.
fn row_outcome(state: &AppState) -> Result<(ItemStatus, Option<String>, Option<String>)> {
    let tool = state
        .transcript
        .entries()
        .iter()
        .find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool),
            _ => None,
        })
        .ok_or("should have the tool entry")?;
    Ok((
        tool.status,
        tool.preview.as_ref().map(display_lines),
        tool.result.as_ref().map(display_lines),
    ))
}

/// WHEN a replayed `nu` record carries content, THE row SHALL carry the card the
/// record's content draws: the fold is content-passed, never args-reading. A
/// record with no content, and no record at all, draw none.
#[test]
fn tool_preview_replayed_nu_record_is_content_passed() -> Result<()> {
    // -- Setup & Fixtures: the same call three ways — filled, stripped, absent.
    let arguments = r#"{"command":"ls | sort"}"#;
    let mut filled = AppState::default();
    reduce_ui(&mut filled, crate::test_support::session_switched());
    reduce_ui(&mut filled, started("nu", arguments));
    reduce_ui(
        &mut filled,
        SessionRecord::Permission(permission_requested(
            tool_call("nu", arguments),
            Some("ls | sort"),
        )),
    );
    let mut stripped = AppState::default();
    reduce_ui(&mut stripped, crate::test_support::session_switched());
    reduce_ui(&mut stripped, started("nu", arguments));
    reduce_ui(
        &mut stripped,
        SessionRecord::Permission(permission_requested(tool_call("nu", arguments), None)),
    );
    let mut absent = AppState::default();
    reduce_ui(&mut absent, crate::test_support::session_switched());
    reduce_ui(&mut absent, started("nu", arguments));

    // -- Check: the filled record draws the command the boundary extracted, and
    // the two content-less lanes agree byte for byte.
    let (_, card, _) = row_outcome(&filled)?;
    let card = card.ok_or("the filled record must draw its card")?;
    assert!(
        card.contains("ls | sort"),
        "the card carries the record's content: {card:?}"
    );
    assert_eq!(
        row_outcome(&stripped)?,
        row_outcome(&absent)?,
        "a record with no content draws what no record draws"
    );
    Ok(())
}

/// WHEN a replayed `edit` record carries the store's stripped facts, THE row
/// SHALL draw no card and SHALL be byte-identical to the same call folded with no
/// record at all: the stored diff stays the completion body.
#[test]
fn tool_preview_replayed_stripped_edit_record_matches_the_gateless_fold() -> Result<()> {
    // -- Setup & Fixtures: the same call, once with the stripped record.
    let arguments = r#"{"path":"a.rs"}"#;
    let outcome = ToolOutcome::Success {
        text: edit_payload("a.rs", "--- a\n+++ b\n"),
    };
    let mut recorded = AppState::default();
    reduce_ui(&mut recorded, crate::test_support::session_switched());
    reduce_ui(&mut recorded, started("edit", arguments));
    reduce_ui(
        &mut recorded,
        SessionRecord::Permission(permission_requested(tool_call("edit", arguments), None)),
    );
    reduce_ui(
        &mut recorded,
        completed_with(
            "edit",
            agnt_runtime::tools::handler::ToolSource::Builtin,
            arguments,
            outcome.clone(),
        ),
    );
    let mut gateless = AppState::default();
    reduce_ui(&mut gateless, crate::test_support::session_switched());
    reduce_ui(&mut gateless, started("edit", arguments));
    reduce_ui(
        &mut gateless,
        completed_with(
            "edit",
            agnt_runtime::tools::handler::ToolSource::Builtin,
            arguments,
            outcome,
        ),
    );

    // -- Check: no card either way, and the rows are byte-identical.
    let recorded_outcome = row_outcome(&recorded)?;
    assert_eq!(recorded_outcome.1, None, "an `edit` record draws no card");
    assert_eq!(
        recorded_outcome,
        row_outcome(&gateless)?,
        "the stripped record changes no byte of the `edit` row"
    );
    assert!(
        recorded_outcome.2.unwrap_or_default().contains("+++ b"),
        "the stored diff stays the completion body"
    );
    Ok(())
}

/// A permission request's card is the content the request carries, attached to
/// the call the request names: the matching pending entry gains the preview in
/// place, and a request naming another call leaves the entry untouched.
#[test]
fn tool_preview_dispatch_sets_preview_in_place_and_ignores_unmatched_key() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    let arguments = r#"{"command":"ls"}"#;
    reduce_ui(&mut state, tool_started(tool_call("nu", arguments)));

    // -- Exec
    apply_permission_request_display(
        &mut state,
        &permission_requested(tool_call("nu", arguments), Some("ls")),
    );

    // -- Check
    assert_eq!(state.transcript.len(), 1, "the preview lives on the entry");
    let tool = tool_entry_at(&state, 0)?;
    let preview = tool.preview.as_ref().ok_or("should have preview")?;
    assert!(display_lines(preview).contains("ls"));

    // -- Exec & Check: a request naming another call leaves the entry unchanged.
    let mut other = AppState::default();
    reduce_ui(&mut other, tool_started(tool_call("nu", arguments)));
    apply_permission_request_display(
        &mut other,
        &permission_requested(tool_call("nu", r#"{"command":"other"}"#), Some("other")),
    );
    assert!(tool_entry_at(&other, 0)?.preview.is_none());
    Ok(())
}

/// A cancelled call's live sequence — Started, the permission card, Completed
/// with the cancelled error kind — leaves ONE tool entry carrying its preview
/// and the Cancelled status.
#[test]
fn tool_preview_between_started_and_cancelled_completed_keeps_one_entry() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    let arguments = r#"{"command":"ls"}"#;
    reduce_ui(&mut state, tool_started(tool_call("nu", arguments)));

    // -- Exec
    apply_permission_request_display(
        &mut state,
        &permission_requested(tool_call("nu", arguments), Some("ls")),
    );
    reduce_ui(
        &mut state,
        tool_completed(
            tool_call("nu", arguments),
            ToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord {
                    kind: ToolErrorKind::Cancelled,
                    message: agnt_runtime::hook::chain::CANCELLED_DISPATCH_MESSAGE.to_string(),
                    details: None,
                },
            },
        ),
    );

    // -- Check
    assert_eq!(state.transcript.len(), 1);
    let tool = tool_entry_at(&state, 0)?;
    assert_eq!(tool.status, ItemStatus::Cancelled);
    let preview = tool.preview.as_ref().ok_or("should have preview")?;
    assert!(display_lines(preview).contains("ls"));
    Ok(())
}

/// WHEN a replayed `Requested` record folds inside the replay window, THE row
/// SHALL carry its card and NO prompt SHALL open: a settled request is not a
/// live question.
#[test]
fn tool_preview_replayed_request_attaches_its_card_without_a_prompt() -> Result<()> {
    // -- Setup & Fixtures: the switch opens the window, then the call and its gate.
    let mut state = AppState::default();
    let arguments = r#"{"command":"ls"}"#;
    reduce_ui(&mut state, crate::test_support::session_switched());
    reduce_ui(&mut state, started("nu", arguments));

    // -- Exec
    reduce_ui(
        &mut state,
        SessionRecord::Permission(permission_requested(tool_call("nu", arguments), Some("ls"))),
    );

    // -- Check
    let tool = state
        .transcript
        .entries()
        .iter()
        .find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool),
            _ => None,
        })
        .ok_or("should have the tool entry")?;
    let preview = tool.preview.as_ref().ok_or("the card attaches")?;
    assert!(display_lines(preview).contains("ls"));
    assert!(
        !state.permission.has_prompt(),
        "a replayed request opens no prompt"
    );
    Ok(())
}

/// WHEN a live gate record carries the producer's content, THE TUI SHALL draw the
/// card that content and the call derive — the one derivation, unchanged.
///
/// The tuiless surfaces compute the same card on demand while the call runs; this
/// surface keeps the gate's own path, so the two cannot drift.
#[test]
fn tool_preview_live_card_is_the_shared_derivation() -> Result<()> {
    // -- Setup & Fixtures: an `edit` whose gate planned a diff.
    let arguments = r#"{"path":"a.rs"}"#;
    let diff = "--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-old\n+new\n";
    let mut state = AppState::default();
    reduce_ui(&mut state, crate::test_support::session_switched());
    reduce_ui(&mut state, started("edit", arguments));
    let call = tool_call("edit", arguments);

    // -- Exec
    reduce_ui(
        &mut state,
        SessionRecord::Permission(permission_requested(call.clone(), Some(diff))),
    );

    // -- Check: the card is the display the shared behavior derives from the call
    // and the producer's content.
    let (_, card, _) = row_outcome(&state)?;
    let expected = call.preview_body(Some(diff)).ok_or("an edit card")?;
    assert_eq!(
        card.ok_or("the gate record draws its card")?,
        display_lines(&expected),
        "the TUI draws the shared derivation"
    );
    Ok(())
}

/// WHEN a live `Requested` record folds, THE arm SHALL keep today's prompt: the
/// card attaches and the question opens.
#[test]
fn tool_preview_live_request_opens_the_prompt() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    let arguments = r#"{"command":"ls"}"#;
    reduce_ui(&mut state, started("nu", arguments));

    // -- Exec
    reduce_ui(
        &mut state,
        SessionRecord::Permission(permission_requested(tool_call("nu", arguments), Some("ls"))),
    );

    // -- Check
    let tool = tool_entry_at(&state, 0)?;
    assert!(tool.preview.is_some(), "the card attaches");
    assert!(
        state.permission.has_prompt(),
        "a live request still opens the prompt"
    );
    Ok(())
}
