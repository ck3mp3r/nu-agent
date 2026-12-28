//! The release arm: a single click keeps its rail toggle and leaves no selection
//! (Q10), while a stationary multi-click keeps the word or row it selected and
//! copies it (Q23, Q1, Q3).

use super::*;

#[test]
fn test_mouse_stationary_double_click_release_keeps_the_word_and_copies_it() -> Result<()> {
    // -- Setup & Fixtures: one assistant row whose content opens with a word, its
    // first click already behind the streak.
    let (mut state, row) = prose_state(InputMode::Normal, "word tail")?;
    fold_click(&mut state, 3, row);
    assert!(
        state.scroll.cell_selection.is_none(),
        "precondition: a single click leaves no selection"
    );

    // -- Exec: a second press and its release on the same cell inside the window.
    assert!(fold_click(&mut state, 3, row));

    // -- Check: the word the press selected survives the release (Q23) and the
    // release copies it (Q3).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("the word selection should survive the release")?;
    assert_eq!(sel.anchor.column, 2);
    assert_eq!(sel.cursor.column, 5);
    assert_eq!(
        state.input.take_clipboard_request(),
        Some("word".to_string()),
        "the multi-click's release copies the word"
    );
    assert_eq!(state.input.mode, InputMode::Normal);
    Ok(())
}

#[test]
fn test_mouse_stationary_triple_click_release_keeps_the_row_and_copies_it() -> Result<()> {
    // -- Setup & Fixtures: a surface of user lines; the third entry's content row
    // reads "line 2" and sits one row below its block.
    let mut state = drag_state(InputMode::Normal, 10);
    let content = u16::try_from(block_row(&state, 2)? + 1)?;
    fold_click(&mut state, 5, content);
    fold_click(&mut state, 5, content);

    // -- Exec: the third press and its release on the same cell.
    assert!(fold_click(&mut state, 5, content));

    // -- Check: the whole content row survives the release, gutter excluded, and
    // the release copies it (Q23, Q3).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("the row selection should survive the release")?;
    assert_eq!(sel.anchor.column, 2, "the row's first content column");
    assert_eq!(sel.cursor.column, ROW_WIDTH - 1);
    assert_eq!(
        state.input.take_clipboard_request(),
        Some("line 2".to_string()),
        "the row copy takes the content and no rail"
    );
    Ok(())
}

#[test]
fn test_mouse_multi_click_on_a_rail_leaves_the_rail_as_it_found_it() -> Result<()> {
    // -- Setup & Fixtures: a settled rail, then an answer line under it. The first
    // click of the streak is an ordinary single click, so it toggles the rail (Q10).
    let mut state = rail_state()?;
    let rail_row = u16::try_from(block_row(&state, 0)?)?;
    assert!(!state.transcript.is_reasoning_expanded(0));
    fold_click(&mut state, 4, rail_row);
    assert!(
        state.transcript.is_reasoning_expanded(0),
        "precondition: the single click toggled the rail"
    );

    // -- Exec: the second press and its release on the same cell.
    assert!(fold_click(&mut state, 4, rail_row));

    // -- Check: the press folds the rail toggle back, so the multi-click leaves the
    // rail as it found it (Q23), and the word selection it made is kept and copied
    // (Q1, Q3).
    assert!(
        !state.transcript.is_reasoning_expanded(0),
        "a multi-click leaves the rail as it found it"
    );
    let sel = state
        .scroll
        .cell_selection
        .ok_or("the word selection should survive the release")?;
    assert!(
        sel.cursor.column > sel.anchor.column,
        "a word run is selected"
    );
    let copied = state
        .input
        .take_clipboard_request()
        .ok_or("the multi-click's release copies its selection")?;
    assert!(!copied.trim().is_empty(), "a rail word is copied");

    // -- Exec & Check: a third press and release inside the window is the triple
    // click: the row is selected and the rail still stays folded.
    assert!(fold_click(&mut state, 4, rail_row));
    assert!(
        !state.transcript.is_reasoning_expanded(0),
        "a triple click toggles no rail either"
    );
    let sel = state
        .scroll
        .cell_selection
        .ok_or("the row selection should survive the release")?;
    assert_eq!(sel.anchor.column, 6, "the row's first content column");
    assert_eq!(sel.cursor.column, ROW_WIDTH - 1);
    assert!(
        state.input.take_clipboard_request().is_some(),
        "the triple click's release copies the row"
    );
    Ok(())
}

#[test]
fn test_mouse_single_click_on_a_rail_still_toggles_it_and_copies_nothing() -> Result<()> {
    // -- Setup & Fixtures: a settled rail. One click is all the gesture does.
    let mut state = rail_state()?;
    let rail_row = u16::try_from(block_row(&state, 0)?)?;

    // -- Exec: a single press and its release on the rail row (Q10).
    assert!(fold_click(&mut state, 4, rail_row));

    // -- Check: the rail opens, no selection is left, and no copy is staged.
    assert!(
        state.transcript.is_reasoning_expanded(0),
        "a single click toggles the rail"
    );
    assert!(state.scroll.cell_selection.is_none());
    assert_eq!(state.input.take_clipboard_request(), None);
    assert_eq!(state.input.mode, InputMode::Normal);
    Ok(())
}

#[test]
fn test_mouse_stationary_multi_click_release_after_the_window_is_a_single_click() -> Result<()> {
    // -- Setup & Fixtures: a rail row clicked once, then pressed again past the
    // window, so the second gesture is a fresh single click (Q12).
    let mut state = rail_state()?;
    let rail_row = u16::try_from(block_row(&state, 0)?)?;
    fold_click(&mut state, 4, rail_row);
    assert!(state.transcript.is_reasoning_expanded(0));

    // -- Exec: the streak is dropped by the window, so the next click toggles again.
    state.mouse.clear();
    assert!(fold_click(&mut state, 4, rail_row));

    // -- Check: the rail folded back (Q10) and the click copied nothing.
    assert!(!state.transcript.is_reasoning_expanded(0));
    assert!(state.scroll.cell_selection.is_none());
    assert_eq!(state.input.take_clipboard_request(), None);
    Ok(())
}
