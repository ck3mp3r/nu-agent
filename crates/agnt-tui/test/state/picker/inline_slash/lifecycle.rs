use super::*;

use agnt_runtime::bus::FactRecord;

/// Inline slash suggestions open on a leading slash with the canonical command
/// list, narrow as the query grows — a query whose letters are not contiguous
/// still finds its commands — close when the query is removed, and never open
/// the command palette.
#[test]
fn inline_slash_suggestions_lifecycle() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = AppState::default();

    // -- Exec: a leading slash opens the inline slash picker.
    state.check_inline_slash("/");

    // -- Check: the canonical command list, selection at 0, not the palette.
    assert_eq!(
        state.picker.render_kind(),
        Some(PickerRenderKind::InlineSlash)
    );
    assert_ne!(
        state.picker.render_kind(),
        Some(PickerRenderKind::CommandPalette)
    );
    let s = state.picker.active_state().ok_or("picker should be open")?;
    assert_eq!(s.selection, 0);
    let ids: Vec<String> = s.options.iter().map(|o| o.id.clone()).collect();
    assert_eq!(
        ids,
        vec![
            "/compact",
            "/uncompact",
            "/mcp",
            "/help",
            "/stats",
            "/status",
            "/models",
            "/agent",
            "/new",
            "/session",
            "/theme",
            "/skills",
            "/plugins",
            "/tools",
        ]
    );

    // -- Exec & Check: the suggestions narrow as the query grows.
    state.check_inline_slash("/c");
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(ids, vec!["/compact", "/uncompact", "/mcp"]);

    state.check_inline_slash("/co");
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(ids, vec!["/compact", "/uncompact"]);

    // -- Exec & Check: a query whose letters skip the ones between still finds
    // the command it spells, and one that skips further narrows to the pair.
    state.check_inline_slash("/skl");
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(ids, vec!["/skills"]);

    state.check_inline_slash("/cmp");
    let ids: Vec<String> = state
        .picker
        .active_state()
        .ok_or("picker should be open")?
        .options
        .iter()
        .map(|o| o.id.clone())
        .collect();
    assert_eq!(ids, vec!["/compact", "/uncompact"]);

    // -- Exec & Check: removing the query closes the picker.
    state.check_inline_slash("");
    assert_eq!(state.picker.render_kind(), None);
    Ok(())
}

/// WHEN `check_inline_slash` replaces the options, THE InlineSlash picker SHALL
/// reset its selection to 0: the highlight follows the narrowed list, never the
/// index the previous keystroke left behind.
#[test]
fn test_state_picker_inline_slash_selection_resets() -> Result<()> {
    // -- Setup & Fixtures: the full command list, both commands offered, selection
    // moved onto /help.
    let mut state = AppState::default();
    assert!(
        state
            .status
            .reduce_fact_record(FactRecord::CommandAvailability(
                crate::test_support::both_commands_available()
            ))
    );
    state.check_inline_slash("/");
    for _ in 0..3 {
        state
            .picker
            .active_state_mut()
            .ok_or("picker should be open")?
            .move_down();
    }
    assert_eq!(
        state
            .picker
            .active_state()
            .ok_or("picker should be open")?
            .selection,
        3,
        "three Down presses reach /help"
    );

    // -- Exec: a later keystroke replaces the options with the narrowed list.
    state.check_inline_slash("/s");

    // -- Check: the selection restarts at the first narrowed entry.
    let s = state.picker.active_state().ok_or("picker should be open")?;
    assert_eq!(s.selection, 0, "replacing the options resets the selection");
    assert_eq!(
        s.options.first().map(|o| o.id.as_str()),
        Some("/stats"),
        "the narrowed list starts at /stats"
    );

    // -- Exec: moving down again, then re-listing the full command set.
    state
        .picker
        .active_state_mut()
        .ok_or("picker should be open")?
        .move_down();
    state.check_inline_slash("/");

    // -- Check: a re-list resets the selection too.
    let s = state.picker.active_state().ok_or("picker should be open")?;
    assert_eq!(
        s.selection, 0,
        "re-listing the command set resets the selection"
    );
    assert_eq!(s.options.first().map(|o| o.id.as_str()), Some("/compact"));
    Ok(())
}
