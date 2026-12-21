use super::*;

use crate::interaction::input::Key;
use agnt_runtime::bus::CompactionAvailability;

/// WHEN a query narrows the list onto a row that cannot run, THE accept SHALL do
/// nothing: the picker keeps its place, the narrowed rows stay as they were, and
/// nothing submits. The machinery reads a row's own answer, never a command's
/// name.
///
/// Delta from the shipped shape: the accept on an all-dim view used to close the
/// popup. The ruling "does nothing" applies uniformly, so the close is gone and
/// the picker stays open.
#[test]
fn test_state_picker_inline_slash_accept_on_a_narrowed_dim_row_does_nothing() -> Result<()> {
    // -- Setup & Fixtures: `/uncompact` is gated, and `/uncomp` narrows the list
    // onto it alone.
    let mut state = AppState::default();
    state.status.command_availability.uncompact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.check_inline_slash("/uncomp");
    assert_eq!(inline_slash_selection(&state)?, 0);

    // -- Exec: the accept lands on the one row, which cannot act.
    let outcome = state.picker.handle_key(Key::Enter, &Default::default());

    // -- Check: the key is consumed, the popup keeps its place, the row stays.
    assert!(
        matches!(outcome, PickerKeyOutcome::Consumed(true)),
        "the accept consumes the key instead of submitting"
    );
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash),
        "the popup stays open"
    );
    let rows: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .filtered()
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(rows, vec!["/uncompact"], "the narrowed rows stay");
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/uncompact"),
        "the selection keeps the dim row"
    );

    // -- Exec: the same key through the reducer.
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);

    // -- Check: nothing is submitted and nothing is queued.
    assert!(changed, "the accept is consumed");
    assert_eq!(
        state.take_next_prompt_for_execution(),
        None,
        "nothing is submitted"
    );
    assert_eq!(state.pending_prompt_count(), 0, "nothing is queued");
    Ok(())
}

/// WHEN Enter/Tab lands on a DIM (unavailable) slash row, THE accept SHALL do
/// nothing: the picker stays open, the selection stays on that row, nothing is
/// submitted or queued, and the nearest selectable neighbour never fires.
#[test]
fn test_state_picker_inline_slash_accept_on_a_dim_row_does_nothing() -> Result<()> {
    // -- Setup & Fixtures: the full list open on the gated /compact row, with the
    // undo offered as the next row that can act — the row a neighbour walk would
    // have submitted.
    let mut state = AppState::default();
    state.status.command_availability.compact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.status.command_availability.uncompact = CompactionAvailability::Available;
    state.check_inline_slash("/");
    assert_eq!(inline_slash_selection(&state)?, 0);
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/compact"),
        "the cursor sits on the dim row"
    );

    // -- Exec: the picker's own accept.
    let outcome = state.picker.handle_key(Key::Enter, &Default::default());

    // -- Check: the key is consumed, nothing is submitted, and the cursor stays.
    assert!(
        matches!(outcome, PickerKeyOutcome::Consumed(true)),
        "the accept on a dim row consumes the key instead of submitting"
    );
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash),
        "the picker stays open"
    );
    assert_eq!(
        inline_slash_selection(&state)?,
        0,
        "the selection stays on the dim row"
    );
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/compact"),
        "the neighbour command never fires"
    );

    // -- Exec: the same key through the reducer.
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Enter), None);

    // -- Check: nothing is queued, no notice appears, and the row stays the dim one.
    assert!(changed, "the accept is consumed");
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash),
        "the picker stays open"
    );
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/compact"),
        "the neighbour command never fires"
    );
    assert_eq!(
        state.take_next_prompt_for_execution(),
        None,
        "nothing is submitted"
    );
    assert_eq!(state.pending_prompt_count(), 0, "nothing is queued");
    assert!(
        state.status.message.status_line().is_empty(),
        "no notice appears"
    );
    Ok(())
}

/// WHEN every offered command cannot run, THE accept SHALL submit nothing and
/// SHALL keep the popup open: the typed text stays in the input.
///
/// Delta from the shipped shape: this view used to close the popup on Enter. The
/// ruling "does nothing" applies uniformly, so the close is gone — the picker
/// stays open and the user's text is untouched.
#[test]
fn test_state_picker_inline_slash_accept_on_an_all_dim_list_does_nothing() -> Result<()> {
    // -- Setup & Fixtures: `/cmp` narrows the list onto the two compaction rows,
    // and both are gated, so every offered row is dim.
    let mut state = AppState::default();
    state.status.command_availability.compact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.status.command_availability.uncompact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.check_inline_slash("/cmp");
    assert!(
        state
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .filtered()
            .iter()
            .all(|o| !o.selectable()),
        "every offered row cannot act"
    );

    // -- Exec
    let outcome = state.picker.handle_key(Key::Tab, &Default::default());

    // -- Check: the key is consumed, nothing is submitted, and the popup stays.
    assert!(
        matches!(outcome, PickerKeyOutcome::Consumed(true)),
        "the accept consumes the key instead of submitting"
    );
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash),
        "the popup stays open"
    );
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/compact"),
        "the selection keeps the dim row"
    );

    // -- Exec: the same key through the reducer.
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::Tab), None);

    // -- Check: nothing is submitted and nothing is queued.
    assert!(changed, "the accept is consumed");
    assert_eq!(
        state.take_next_prompt_for_execution(),
        None,
        "nothing is submitted"
    );
    assert_eq!(state.pending_prompt_count(), 0, "nothing is queued");
    Ok(())
}

/// WHEN Enter/Tab lands on an AVAILABLE slash row, THE accept SHALL submit it
/// exactly as before: a dim row elsewhere in the list changes nothing.
#[test]
fn test_state_picker_inline_slash_accept_on_an_available_row_submits() -> Result<()> {
    // -- Setup & Fixtures: the full list with the gated /compact row first and the
    // undo offered next, walked one step down onto the row that can act.
    let mut state = AppState::default();
    state.status.command_availability.compact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.status.command_availability.uncompact = CompactionAvailability::Available;
    state.check_inline_slash("/");
    state.picker.handle_key(Key::Down, &Default::default());
    assert_eq!(inline_slash_selection(&state)?, 1);

    // -- Exec
    let outcome = state.picker.handle_key(Key::Enter, &Default::default());

    // -- Check: the row under the cursor is the one accepted, and it is submitted.
    assert!(
        matches!(outcome, PickerKeyOutcome::Submit(SubmitAction::SlashAccept)),
        "an available row still submits"
    );
    assert_eq!(
        state.picker.selected_slash_label().as_deref(),
        Some("/uncompact"),
        "the accepted label is the row under the cursor"
    );
    Ok(())
}
