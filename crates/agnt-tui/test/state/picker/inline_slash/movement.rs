use super::*;

use crate::interaction::input::Key;
use agnt_runtime::bus::CompactionAvailability;

/// WHEN a command in the inline-slash list cannot run, THE line moves SHALL step
/// over its row: the walk lands on the next option that can act, wraps in both
/// directions, and a list with nothing selectable keeps the selection still.
#[test]
fn test_state_picker_inline_slash_moves_skip_unavailable_rows() -> Result<()> {
    // -- Setup & Fixtures: /compact is gated and the list starts on it, while the
    // undo still has work — only the sweep's row is skipped.
    let mut state = AppState::default();
    state.status.command_availability.compact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.status.command_availability.uncompact = CompactionAvailability::Available;
    state.check_inline_slash("/");
    state
        .picker
        .active_state_mut()
        .ok_or("picker should be open")?
        .selection = 1;

    // -- Exec: one step up from /uncompact, whose neighbour is the gated row.
    state.picker.handle_key(Key::Up, &Default::default());

    // -- Check: the walk skips /compact and wraps onto the last option.
    assert_eq!(
        inline_slash_selection(&state)?,
        12,
        "the walk skips the gated row and wraps"
    );

    // -- Exec & Check: one step down from the last option wraps to the first
    // option that can act.
    state.picker.handle_key(Key::Down, &Default::default());
    assert_eq!(
        inline_slash_selection(&state)?,
        1,
        "the walk skips the gated row forward"
    );

    // -- Setup & Fixtures: the narrowed list holds two gated rows alone.
    state.status.command_availability.uncompact =
        CompactionAvailability::Unavailable(REASON.to_string());
    state.check_inline_slash("/cmp");
    assert_eq!(inline_slash_selection(&state)?, 0);

    // -- Exec & Check: nothing is selectable, so both moves keep the selection.
    state.picker.handle_key(Key::Down, &Default::default());
    assert_eq!(
        inline_slash_selection(&state)?,
        0,
        "an all-unavailable list keeps its selection"
    );
    state.picker.handle_key(Key::Up, &Default::default());
    assert_eq!(
        inline_slash_selection(&state)?,
        0,
        "an all-unavailable list keeps its selection"
    );
    Ok(())
}
