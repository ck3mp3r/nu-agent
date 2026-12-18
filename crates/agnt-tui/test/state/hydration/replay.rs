use super::*;

// region:    --- Replay

use crate::test_support::deliver_outbound;

/// The determinism invariant: replaying the store's record log equals folding
/// the same log live — entries, status tokens, compaction bookkeeping, and
/// every display in the preview slot (`result` stays empty, exactly as the
/// hand-builder left it).
#[test]
fn test_state_hydration_replay_matches_live_reduction() -> Result<()> {
    // -- Setup & Fixtures
    let records = persisted_session();
    let live = live_reduction(&records);
    let mut replayed = AppState::default();

    // -- Exec
    replayed.replay_records(records);

    // -- Check: the same entries, in the same order. The compaction row's label
    // reads `history` in both folds: the projected record names no source.
    assert_eq!(
        replayed.transcript.entries().len(),
        live.transcript.entries().len(),
        "the replayed entries must match the live entries one for one"
    );
    for (replayed_entry, live_entry) in replayed
        .transcript
        .entries()
        .iter()
        .zip(live.transcript.entries())
    {
        if matches!(replayed_entry, TranscriptEntry::Task(_)) {
            continue;
        }
        assert_eq!(entry_text(replayed_entry), entry_text(live_entry));
    }
    assert_eq!(
        entry_roles(&replayed),
        vec![
            "user",
            "assistant",
            "tool",
            "user",
            "task",
            "assistant",
            "assistant"
        ],
        "one entry per persisted fact: the compaction call line plus its summary"
    );

    // -- Check: the completion body is derived from the persisted result data,
    // the same derivation the live path runs — an `edit` row shows its diff —
    // and the gate-preview slot stays empty, because the gate's diff was never
    // in the transcript.
    let tool = replayed
        .transcript
        .entries()
        .iter()
        .find_map(|entry| match entry {
            TranscriptEntry::Tool(tool) => Some(tool),
            _ => None,
        })
        .ok_or("should have the replayed tool entry")?;
    assert_eq!(tool.status, ItemStatus::Done, "the persisted verdict");
    assert!(
        tool.preview.is_none(),
        "a log without gate facts derives no card"
    );
    let result = tool.result.as_ref().ok_or("should have the edit body")?;
    assert!(
        display_text(result).contains("+++ b"),
        "the persisted diff is the completion body"
    );

    // -- Check: the compaction bookkeeping is the live bookkeeping. The
    // projected record names no source, so both folds draw the drawer's replay
    // label.
    assert_eq!(
        replayed.compaction.blocks.len(),
        live.compaction.blocks.len()
    );
    assert_eq!(replayed.compaction.blocks.len(), 1);
    assert_eq!(replayed.compaction.blocks[0].source, "history");
    assert_eq!(live.compaction.blocks[0].source, "history");

    // -- Check: the displayed tokens. Both folds place the totals their log
    // recorded, and the compaction row clears what came before it: no fold
    // invents a figure the log does not carry.
    assert_eq!(token_state(&replayed), token_state(&live));
    assert_eq!(
        token_state(&replayed).2,
        None,
        "the compaction cleared the placed total"
    );

    // -- Check: the replay ends at rest, not mid-turn.
    assert_eq!(replayed.phase, UiPhase::Idle);
    assert!(!replayed.input_locked);
    Ok(())
}

/// A replayed tool call holds ONE terminal entry whose completion body is
/// derived from the persisted result data — the same shape the live path leaves.
#[test]
fn test_state_hydration_replay_lands_one_terminal_tool_entry() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();
    let diff = "--- a\n+++ b\n";

    // -- Exec
    state.replay_records(reload_log([
        reloaded_tool(
            "edit",
            r#"{"path":"a.rs"}"#,
            ToolOutcome::Success {
                text: edit_result("a.rs", diff),
            },
        ),
        reloaded_turn_end(),
    ]));

    // -- Check
    assert_eq!(state.transcript.len(), 1, "one call, one entry");
    let entry = state
        .transcript
        .entries()
        .first()
        .ok_or("should have the tool entry")?;
    let TranscriptEntry::Tool(tool) = entry else {
        return Err("expected a Tool entry".into());
    };
    assert_eq!(tool.status, ItemStatus::Done);
    assert!(
        tool.preview.is_none(),
        "a log without gate facts derives no card"
    );
    let result = tool
        .result
        .as_ref()
        .ok_or("should have the completion body")?;
    assert!(
        display_text(result).contains("+++ b"),
        "the persisted diff is the completion body"
    );
    Ok(())
}

/// The replayed effects are discarded: the queues are empty, and the prompt
/// rows still landed in the transcript through the drain.
#[test]
fn test_state_hydration_replay_discards_pending_effects() -> Result<()> {
    // -- Setup & Fixtures
    let cancel_controller = CancelController::default();
    let mut state = AppState::default();

    // -- Exec
    state.replay_records(reload_log([
        reloaded_prompt("restored question"),
        reloaded_assistant("restored answer"),
        reloaded_turn_end(),
    ]));

    // -- Check: nothing is left to execute.
    assert_eq!(
        state.prompt_items().len(),
        1,
        "the prompt is history, not work"
    );
    assert_eq!(state.pending_prompt_count(), 0, "nothing waits to run");
    assert!(deliver_outbound(&mut state, &cancel_controller).is_empty());

    // -- Check: the drain still placed the user row.
    assert_eq!(
        entry_roles(&state),
        vec!["user", "assistant"],
        "the prompt row lands through the drain"
    );
    Ok(())
}

/// WHEN the replay folds a stamped prompt row, THE replay lane SHALL place the
/// row, SHALL drain the submission the placement rode, and SHALL leave no
/// `OrchestratorEvent` and no launch request for a later drain.
#[test]
fn test_state_hydration_replay_places_the_row_and_drains_its_submission() -> Result<()> {
    // -- Setup & Fixtures: one stamped persisted row.
    let cancel_controller = CancelController::default();
    let mut state = AppState::default();
    let stamped = reloaded_prompt_stamped(
        "replayed question",
        1_765_000_000_123,
        "openai/gpt-5",
        "coder",
    );

    // -- Exec
    state.replay_records(reload_log([stamped, reloaded_turn_end()]));

    // -- Check: the row landed, carrying the record's stored facts.
    let rows = user_rows(&state);
    assert_eq!(rows.len(), 1, "one persisted row, one entry");
    assert_eq!(rows[0].markdown, "replayed question");
    assert_eq!(rows[0].timestamp_millis, Some(1_765_000_000_123));
    assert_eq!(rows[0].model.as_deref(), Some("openai/gpt-5"));
    assert_eq!(rows[0].agent.as_deref(), Some("coder"));

    // -- Check: the submission the placement rode is drained, so the replay
    // leaves nothing for a later drain to re-execute, and opens no panel.
    assert_eq!(state.pending_prompt_count(), 0, "nothing waits to run");
    assert!(
        deliver_outbound(&mut state, &cancel_controller).is_empty(),
        "the replay's outbound effects are not re-executed"
    );
    assert!(
        state.take_next_launch_request().is_none(),
        "a persisted row opens no panel"
    );
    Ok(())
}

/// WHEN a run of adjacent replayed prompts folds, THE transcript SHALL carry one
/// entry per persisted row and the coalesced block shape the live gate pins: a
/// block whose text is the newline join replays verbatim, so it paints one row
/// per message (`test_renderer_layout_coalesced_user_turn_paints_one_row_per_prompt`).
#[test]
fn test_state_hydration_replay_keeps_the_coalesced_block_shape() -> Result<()> {
    // -- Setup & Fixtures: a coalesced block, then a later prompt.
    let mut state = AppState::default();

    // -- Exec
    state.replay_records(reload_log([
        reloaded_prompt("first message\nsecond message"),
        reloaded_assistant("answer"),
        reloaded_prompt("third message"),
        reloaded_turn_end(),
    ]));

    // -- Check: two entries, and the block stays ONE entry carrying the join.
    let rows = user_rows(&state);
    assert_eq!(rows.len(), 2, "one entry per persisted row");
    assert_eq!(
        rows[0].markdown, "first message\nsecond message",
        "the coalesced block replays verbatim"
    );
    assert_eq!(rows[1].markdown, "third message");
    Ok(())
}

/// WHEN the replay folds a stamped prompt, THE pushed entry SHALL hold exactly
/// the event's facts; an unstamped prompt SHALL stay field-less.
#[test]
fn test_state_hydration_stamped_replay_carries_the_facts() -> Result<()> {
    // -- Setup & Fixtures: one stamped prompt, one without facts.
    let stamped =
        reloaded_prompt_stamped("stamped prompt", 1_765_000_000_000, "openai/gpt-5", "coder");
    let plain = reloaded_prompt("plain prompt");
    let mut state = AppState::default();

    // -- Exec
    state.replay_records(reload_log([stamped, plain, reloaded_turn_end()]));

    // -- Check: the stamped row holds the snapshot's values verbatim.
    let rows: Vec<&MessageEntry> = state
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            TranscriptEntry::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 2, "both prompts replay a row");
    assert_eq!(rows[0].timestamp_millis, Some(1_765_000_000_000));
    assert_eq!(rows[0].model.as_deref(), Some("openai/gpt-5"));
    assert_eq!(rows[0].agent.as_deref(), Some("coder"));

    // -- Check: the fact-less row invents nothing.
    assert_eq!(rows[1].timestamp_millis, None);
    assert_eq!(rows[1].model, None);
    assert_eq!(rows[1].agent, None);
    Ok(())
}

/// The mermaid render the boundary fills a card with, as the fixture's preview
/// command answers it.
const MERMAID_PREVIEW: &str = "graph TD\nnodes: a, b\nedges:\n  a --> b";

/// The `{ result, display }` answer the mermaid tool leaves in the transcript.
const MERMAID_RESULT: &str =
    r#"{"result":"wrote diagram.md","display":"graph TD\nnodes: a, b\nedges:\n  a --> b"}"#;

/// The mermaid tool's arguments, as the store keeps them.
const MERMAID_ARGS: &str = r#"{"content":"graph TD; a-->b","path":"diagram.md"}"#;

/// WHEN a replayed call's log carries a filled gate record, THE row SHALL carry
/// the card its content draws and settle at the persisted verdict with the
/// stored result body: the record is transport, the fold renders it.
#[test]
fn test_state_hydration_replay_plugin_card_rides_the_gate_facts() -> Result<()> {
    // -- Setup & Fixtures: the boundary's filled record for a plugin call.
    let mut state = AppState::default();
    let records = gated_pair(
        "write_diagram",
        MERMAID_ARGS,
        MERMAID_RESULT,
        gate("write_diagram", MERMAID_ARGS, Some(MERMAID_PREVIEW)),
    );

    // -- Exec
    state.replay_records(records);

    // -- Check
    assert_eq!(state.transcript.len(), 1, "one call, one entry");
    let entry = state
        .transcript
        .entries()
        .first()
        .ok_or("should have the tool entry")?;
    let TranscriptEntry::Tool(tool) = entry else {
        return Err("expected a Tool entry".into());
    };
    let preview = tool.preview.as_ref().ok_or("the row carries its card")?;
    assert_eq!(
        display_text(preview),
        MERMAID_PREVIEW,
        "the card is the record's content, drawn verbatim"
    );
    assert_eq!(tool.status, ItemStatus::Done, "the persisted verdict");
    assert!(
        tool.result.is_some(),
        "the stored result body stays on the row"
    );
    Ok(())
}

/// WHEN a replayed plugin record carries no content — stripped, or a tool the
/// session could not render — THE row SHALL draw no card and SHALL settle at the
/// persisted verdict with the stored result body.
#[test]
fn test_state_hydration_replay_stripped_plugin_record_draws_no_card() -> Result<()> {
    // -- Setup & Fixtures: the store's stripped facts, no content.
    let mut state = AppState::default();
    let records = gated_pair(
        "write_diagram",
        MERMAID_ARGS,
        MERMAID_RESULT,
        gate("write_diagram", MERMAID_ARGS, None),
    );

    // -- Exec
    state.replay_records(records);

    // -- Check
    let entry = state
        .transcript
        .entries()
        .first()
        .ok_or("should have the tool entry")?;
    let TranscriptEntry::Tool(tool) = entry else {
        return Err("expected a Tool entry".into());
    };
    assert!(
        tool.preview.is_none(),
        "a record with no content draws no card"
    );
    assert_eq!(tool.status, ItemStatus::Done, "the persisted verdict");
    assert!(
        tool.result.is_some(),
        "the stored result body stays on the row"
    );
    Ok(())
}

/// WHEN a replayed `edit` record carries no content, THE row SHALL draw no card
/// and its completion body SHALL stay the stored diff — byte-identical to the
/// same call folding with no record at all.
#[test]
fn test_state_hydration_replay_stripped_edit_record_matches_the_gateless_fold() -> Result<()> {
    // -- Setup & Fixtures: the same stored call, once with the stripped record
    // and once with none.
    let arguments = r#"{"path":"a.rs"}"#;
    let result = edit_result("a.rs", "--- a\n+++ b\n");
    let mut with_record = AppState::default();
    with_record.replay_records(gated_pair(
        "edit",
        arguments,
        &result,
        gate("edit", arguments, None),
    ));
    let mut without_record = AppState::default();
    without_record.replay_records(reload_log([
        reloaded_tool(
            "edit",
            arguments,
            ToolOutcome::Success {
                text: result.clone(),
            },
        ),
        reloaded_turn_end(),
    ]));

    // -- Check: no card either way, and the rows are byte-identical.
    let row = |state: &AppState| -> Result<(ItemStatus, Option<String>, String)> {
        let entry = state
            .transcript
            .entries()
            .first()
            .ok_or("should have the tool entry")?;
        let TranscriptEntry::Tool(tool) = entry else {
            return Err("expected a Tool entry".into());
        };
        Ok((
            tool.status,
            tool.preview.as_ref().map(display_text),
            tool.result.as_ref().map(display_text).unwrap_or_default(),
        ))
    };
    let recorded = row(&with_record)?;
    let gateless = row(&without_record)?;
    assert_eq!(recorded.1, None, "an `edit` record draws no card");
    assert_eq!(
        recorded, gateless,
        "the stripped record changes no byte of the `edit` row"
    );
    assert!(
        recorded.2.contains("+++ b"),
        "the stored diff stays the completion body"
    );
    Ok(())
}

// endregion: --- Replay
