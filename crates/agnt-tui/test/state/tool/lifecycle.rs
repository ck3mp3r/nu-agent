use super::*;

// ---------------------------------------------------------------------------
// The settle measure (tool rail)
// ---------------------------------------------------------------------------

/// WHEN a `nu` call's completion carries a measure, THE ENTRY CARRIES it in
/// place, so the settled rail prints the call's own time; a completion with no
/// measure — a replayed row, or a displaced stamp — leaves the entry at the
/// bound-only line.
#[test]
fn test_state_tool_settle_measure_lands_on_the_entry() -> Result<()> {
    // -- Setup & Fixtures: a dispatched `nu` call.
    let mut state = AppState::default();
    reduce_ui(&mut state, started("nu", r#"{"command":"ls"}"#));
    assert_eq!(
        tool_entry_at(&state, 0)?.elapsed_millis,
        None,
        "a running call has no measure"
    );

    // -- Exec: the completion carries the producer's time.
    reduce_ui(
        &mut state,
        completed_with(
            "nu",
            agnt_runtime::tools::handler::ToolSource::Builtin,
            r#"{"command":"ls"}"#,
            outcome_of(ToolStatus::Success, "{}"),
        ),
    );

    // -- Check: one entry, morphed in place, carrying the measure.
    assert_eq!(state.transcript.len(), 1, "the settle morphs in place");
    let entry = tool_entry_at(&state, 0)?;
    assert_eq!(entry.status, ItemStatus::Done);
    assert_eq!(entry.elapsed_millis, Some(5));
    let rows = entry.call_rows();
    let row: String = rows
        .first()
        .ok_or("the entry draws its rail row")?
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect();
    assert_eq!(row, "nu · ⏱ 5ms", "the entry's own row reads the measure");
    Ok(())
}

/// WHILE a `nu` call runs live, THE rail SHALL print the bound it was given;
/// WHEN a replay folds the same call, THE rail SHALL print no timing at all.
#[test]
fn test_state_tool_running_nu_rail_prints_the_bound_only_when_live() -> Result<()> {
    // -- Setup & Fixtures: a live dispatch, and the same record replayed.
    let arguments = r#"{"command":"ls","timeout_seconds":30}"#;
    let mut live = AppState::default();
    let mut replayed = AppState::default();

    // -- Exec
    reduce_ui(&mut live, started("nu", arguments));
    replayed.replay_records([started("nu", arguments)]);

    // -- Check: the live entry carries the bound and prints it as the hourglass.
    let entry = tool_entry_at(&live, 0)?;
    assert_eq!(
        entry.requested_seconds,
        Some(30),
        "the live bound is stamped"
    );
    let row: String = entry
        .call_rows()
        .first()
        .ok_or("the entry draws its rail row")?
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect();
    assert_eq!(
        row, "nu · \u{231b}\u{fe0e} 30s",
        "the live rail reads its bound"
    );

    // -- Check: the replayed entry carries no bound and prints no timing.
    let entry = tool_entry_at(&replayed, 0)?;
    assert_eq!(
        entry.requested_seconds, None,
        "a replayed entry carries no bound"
    );
    let row: String = entry
        .call_rows()
        .first()
        .ok_or("the entry draws its rail row")?
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect();
    assert_eq!(row, "nu", "a replayed rail reads the name alone");
    Ok(())
}

// ---------------------------------------------------------------------------
// In-place tool entry mutation (task 7ab65c6a)
// ---------------------------------------------------------------------------

/// The arguments of the edit calls these tests drive.
const EDIT_ARGUMENTS: &str = r#"{"path":"a.rs"}"#;

/// The diff content the producer supplies for the edit cards these tests attach.
const EDIT_DIFF: &str = "--- a/a.rs\n+++ b/a.rs\n";

/// A dispatched call creates exactly one tool entry; its completion and its
/// preview mutate that entry in place without pushing a new one.
#[test]
fn start_finish_and_preview_mutate_one_entry_in_place() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec
    start_tool(&mut state, &tool_call("read", "{}"));

    // -- Check: one entry only — no separate spacer, no separate display entry.
    assert_eq!(state.transcript.len(), 1);
    assert_eq!(tool_entry_at(&state, 0)?.status, ItemStatus::InProgress);

    // -- Exec
    finish_tool(&mut state, &tool_call("read", "{}"), ToolStatus::Success);

    // -- Check: finish must not push a new entry.
    assert_eq!(state.transcript.len(), 1);
    assert_eq!(tool_entry_at(&state, 0)?.status, ItemStatus::Done);

    // -- Setup & Fixtures: a preview set with a valid height index.
    let mut preview_state = AppState::default();
    let width = 80usize;
    start_tool(&mut preview_state, &tool_call("edit", EDIT_ARGUMENTS));
    preview_state.transcript.rebuild_memo(width);
    let rows_before = preview_state.transcript.total_visual_rows();
    assert!(
        preview_state.transcript.memo_valid(width),
        "precondition: index must be valid before the preview is set"
    );

    // -- Exec
    let preview = edit_preview();
    preview_state.tool.set_tool_preview(
        &mut preview_state.transcript,
        &ToolCallId::new("edit", EDIT_ARGUMENTS),
        &preview,
    );

    // -- Check: the preview lands on the entry and pushes nothing.
    assert_eq!(preview_state.transcript.len(), 1);
    let entry = tool_entry_at(&preview_state, 0)?;
    assert_eq!(entry.preview.as_ref(), Some(&preview));

    // -- Check: the in-place mutation defers its measure, so the index stays
    // valid and the frame's flush carries the preview rows.
    assert!(
        preview_state.transcript.memo_valid(width),
        "an in-place preview mutation must keep the height index valid"
    );
    preview_state.transcript.ensure_memo(width);
    assert!(
        preview_state.transcript.total_visual_rows() > rows_before,
        "the preview content must add visual rows"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Preview-path height index (task 69706655)
// ---------------------------------------------------------------------------

/// `set_tool_preview` mutates the tool entry in place and defers its measure to
/// the frame, so the index stays valid and the frame's flush agrees with a
/// wholesale rebuild — both when the tool entry is last and when another entry
/// follows it.
#[test]
fn set_tool_preview_defers_to_the_frame_that_matches_a_wholesale_index() -> Result<()> {
    // -- Setup & Fixtures: a tool call with a valid index at width 80.
    let width = 80usize;
    let mut state = AppState::default();
    start_tool(&mut state, &tool_call("edit", EDIT_ARGUMENTS));
    state.transcript.rebuild_memo(width);
    assert!(
        state.transcript.memo_valid(width),
        "precondition: index must be valid before the preview is set"
    );

    // -- Exec: the preview lands on the tail entry.
    state.tool.set_tool_preview(
        &mut state.transcript,
        &ToolCallId::new("edit", EDIT_ARGUMENTS),
        &edit_preview(),
    );

    // -- Check: one entry, index still valid, and the frame's flush matches a
    // wholesale rebuild.
    assert_eq!(state.transcript.len(), 1);
    assert!(state.transcript.memo_valid(width));
    state.transcript.ensure_memo(width);
    assert_eq!(
        state.transcript.total_visual_rows(),
        wholesale_total_rows(&state, width),
        "the frame's flush must match a wholesale rebuild after a tail preview"
    );

    // -- Setup & Fixtures: a user entry after the tool entry.
    let mut mid = AppState::default();
    start_tool(&mut mid, &tool_call("edit", EDIT_ARGUMENTS));
    mid.transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::User,
            markdown: "later turn".to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    mid.transcript.rebuild_memo(width);
    assert!(
        mid.transcript.memo_valid(width),
        "precondition: index must be valid before the preview is set"
    );

    // -- Exec: the preview lands on the first entry, before the user entry.
    mid.tool.set_tool_preview(
        &mut mid.transcript,
        &ToolCallId::new("edit", EDIT_ARGUMENTS),
        &edit_preview(),
    );

    // -- Check: the mutation keeps the entry count, leaves the index valid, and
    // the frame's flush matches a wholesale rebuild.
    assert_eq!(mid.transcript.len(), 2);
    assert!(mid.transcript.memo_valid(width));
    mid.transcript.ensure_memo(width);
    assert_eq!(
        mid.transcript.total_visual_rows(),
        wholesale_total_rows(&mid, width),
        "the frame's flush must match a wholesale rebuild after a mid-list preview"
    );
    Ok(())
}

// -- Test Support

/// WHEN a card attaches through the tool bookkeeping, THE preview SHALL land on
/// the entry holding that call — the index-correctness pin.
#[test]
fn card_attach_lands_on_the_calls_own_entry() -> Result<()> {
    // -- Setup & Fixtures: a call in flight, then a user entry, so the call's
    // entry is not the tail.
    let width = 80usize;
    let mut state = AppState::default();
    start_tool(&mut state, &tool_call("edit", EDIT_ARGUMENTS));
    state
        .transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::User,
            markdown: "later turn".to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    state.transcript.rebuild_memo(width);

    // -- Exec: the card arrives with the call the gate saw, and the diff the
    // producer computed.
    let attached = state.tool.set_preview(
        &mut state.transcript,
        &tool_call("edit", EDIT_ARGUMENTS),
        true,
        Some(EDIT_DIFF),
    );
    assert!(attached, "the in-flight call must take the preview");

    // -- Check: exactly one entry carries the preview and it is the tool entry,
    // not the user entry that follows it.
    let with_preview = state
        .transcript
        .entries()
        .iter()
        .filter(|entry| matches!(entry, TranscriptEntry::Tool(tool) if tool.preview.is_some()))
        .count();
    assert_eq!(with_preview, 1, "exactly one entry carries the preview");
    assert!(
        matches!(
            state.transcript.entries().last(),
            Some(TranscriptEntry::Message(_))
        ),
        "the user entry must stay untouched at the tail"
    );
    Ok(())
}

/// The diff preview `set_tool_preview` attaches in these tests.
fn edit_preview() -> Display {
    Display {
        title: Some("edit a.rs".to_string()),
        sections: vec![DisplaySection {
            label: Some("changes".to_string()),
            kind: ContentKind::Diff {
                language: "diff".to_string(),
                path: "test.rs".to_string(),
            },
            content: "--- a\n+++ b\n".to_string(),
            stats: None,
        }],
    }
}

/// Total visual rows a wholesale rebuild of the same blocks produces.
fn wholesale_total_rows(state: &AppState, width: usize) -> usize {
    let mut wholesale = state.transcript.clone();
    wholesale.rebuild_memo(width);
    wholesale.total_visual_rows()
}
