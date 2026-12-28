//! The click counts a press resolves to a unit: the word run (Q19), the blank run
//! (Q22), the row, the drag that continues the matched unit (Q13), and the Shift
//! extend (Q21).

use super::*;

#[test]
fn test_mouse_double_click_selects_the_word_and_triple_click_the_row() -> Result<()> {
    // -- Setup & Fixtures: one assistant row whose content opens with a word.
    let (mut state, row) = prose_state(InputMode::Normal, "word tail")?;

    // -- Exec: two presses on one cell inside the window.
    assert!(fold_press(&mut state, 3, row));
    assert!(fold_press(&mut state, 3, row));

    // -- Check: the word run is the selection (Q19).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 2, "the run's first column");
    assert_eq!(sel.cursor.column, 5, "the run's last column");
    assert_eq!(state.input.mode, InputMode::Normal);

    // -- Exec: a third press on the same cell.
    assert!(fold_press(&mut state, 3, row));

    // -- Check: the whole content row is the selection, gutter excluded (Q1).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 2, "the row's first content column");
    assert_eq!(sel.cursor.column, ROW_WIDTH - 1);

    // -- Exec & Check: a fourth press stays on the row rather than starting over.
    fold_press(&mut state, 3, row);
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 2, "the row's first content column");
    assert_eq!(sel.cursor.column, ROW_WIDTH - 1);
    Ok(())
}

#[test]
fn test_mouse_double_click_on_a_blank_cell_takes_the_whitespace_run() -> Result<()> {
    // -- Setup & Fixtures: a row with two spaces between two words: the lane head
    // takes columns 0 and 1, the 'a' sits on 2, the spaces on 3 and 4.
    let (mut state, row) = prose_state(InputMode::Normal, "a  b")?;

    // -- Exec: two presses on the first blank cell between the words.
    assert!(fold_press(&mut state, 3, row));
    assert!(fold_press(&mut state, 3, row));

    // -- Check: the selection is the blank run around that cell (Q22).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 3, "the run's first blank column");
    assert_eq!(sel.cursor.column, 4, "the run's last blank column");
    Ok(())
}

#[test]
fn test_mouse_drag_after_a_double_or_triple_click_extends_by_unit() -> Result<()> {
    // -- Setup & Fixtures: a row of three words.
    let (mut state, row) = prose_state(InputMode::Normal, "alpha beta gamma")?;

    // -- Exec: a double click on the first word, then a drag onto the third.
    assert!(fold_press(&mut state, 3, row));
    assert!(fold_press(&mut state, 3, row));
    assert!(fold_drag(&mut state, 15, row));

    // -- Check: the drag extended word by word (Q13) — the cursor takes the whole
    // run under the pointer, which is the word "gamma".
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 2, "the first word's first column");
    assert_eq!(
        sel.cursor.column, 17,
        "the word under the pointer's last column"
    );

    // -- Setup & Fixtures: a plain surface of user lines, so a drag can land on a
    // row other than the press's.
    let mut state = drag_state(InputMode::Normal, 10);

    // -- Exec: three presses on the second row's word, then a drag onto the sixth.
    assert!(fold_press(&mut state, 5, 1));
    assert!(fold_press(&mut state, 5, 1));
    assert!(fold_press(&mut state, 5, 1));
    assert!(fold_drag(&mut state, 5, 6));

    // -- Check: the drag extended row by row (Q13): the anchor takes the pressed
    // row's first content column and the cursor the dragged row's last.
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 1);
    assert_eq!(sel.anchor.column, 2, "the user rail's first content column");
    assert_eq!(sel.cursor.plan_row, 6);
    assert_eq!(sel.cursor.column, ROW_WIDTH - 1);
    Ok(())
}

#[test]
fn test_mouse_shift_press_extends_from_the_anchor() -> Result<()> {
    // -- Setup & Fixtures: a press on the third row.
    let mut state = drag_state(InputMode::Normal, 10);
    assert!(fold_press(&mut state, 5, 2));

    // -- Exec: a Shift press on the sixth row.
    assert!(fold_shift_press(&mut state, 7, 6, true));

    // -- Check: the anchor stays where the plain press put it (Q21).
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.anchor.column, 5);
    assert_eq!(sel.cursor.plan_row, 6);
    assert_eq!(sel.cursor.column, 7);

    // -- Exec & Check: a drag after the Shift press extends the same way.
    assert!(fold_drag(&mut state, 9, 8));
    let sel = state
        .scroll
        .cell_selection
        .ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.cursor.plan_row, 8);
    Ok(())
}
