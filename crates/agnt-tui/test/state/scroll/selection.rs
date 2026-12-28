//! Unit tests for the press and the drag the mouse gesture arms hand
//! [`ScrollState`]: the selection start, its extension, and the Shift extend.

use super::*;

use ratatui::layout::Rect;

use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;

use crate::state::selection::{CellHit, CellUnit};

// region:    --- Test Support

/// The row width the pane paints at for an 80-column content area.
const ROW_WIDTH: usize = 78;

/// A store of `count` user lines measured at the pane's row width.
fn store_of(count: usize) -> TranscriptStore {
    let mut store = TranscriptStore::default();
    for index in 0..count {
        store.push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::User,
            markdown: format!("line {index}"),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    }
    store.rebuild_memo(ROW_WIDTH);
    store
}

/// A scroll state whose pane covers rows 0..20 of an 80-column frame.
fn scroll_over(store: &TranscriptStore) -> ScrollState {
    ScrollState {
        transcript_area: Rect::new(0, 0, 80, 20),
        total_visual_rows: store.total_visual_rows(),
        ..Default::default()
    }
}

/// The hit of the cell the gesture landed on at `(column, row)`.
fn press(store: &TranscriptStore, scroll: &ScrollState, column: u16, row: u16) -> Result<CellHit> {
    scroll
        .hit_test(store, column, row)
        .ok_or_else(|| format!("({column}, {row}) names no cell").into())
}

// endregion: --- Test Support

#[test]
fn test_scroll_state_press_cell_at_starts_selection_and_focuses_transcript() -> Result<()> {
    // -- Setup & Fixtures: a tail-following pane focused on the input.
    let store = store_of(10);
    let mut scroll = scroll_over(&store);
    assert_eq!(scroll.pane_focus, PaneFocus::Input);
    assert!(scroll.following_tail);
    assert!(scroll.cell_selection.is_none());
    let hit = press(&store, &scroll, 5, 2)?;

    // -- Exec: a press on the third row.
    let changed = scroll.press_cell_at(&hit, CellUnit::Cell, false);

    // -- Check: the transcript takes the focus, the tail clears, and a selection
    // starts on the cell under the pointer.
    assert!(changed);
    assert_eq!(scroll.pane_focus, PaneFocus::Transcript);
    assert!(!scroll.following_tail);
    let sel = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.anchor.column, 5);
    assert_eq!(sel.cursor, sel.anchor);
    Ok(())
}

#[test]
fn test_scroll_state_drag_cell_at_extends_the_selection() -> Result<()> {
    // -- Setup & Fixtures: a selection anchored on the third row.
    let store = store_of(10);
    let mut scroll = scroll_over(&store);
    let anchored = press(&store, &scroll, 5, 2)?;
    assert!(scroll.press_cell_at(&anchored, CellUnit::Cell, false));
    let dragged = press(&store, &scroll, 8, 5)?;

    // -- Exec: a drag further down.
    let changed = scroll.drag_cell_at(&dragged, CellUnit::Cell);

    // -- Check: the cursor moves and the anchor stays.
    assert!(changed);
    let sel = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.anchor.column, 5);
    assert_eq!(sel.cursor.plan_row, 5);
    assert_eq!(sel.cursor.column, 8);

    // -- Exec & Check: a drag back onto the anchor cell collapses the range.
    assert!(scroll.drag_cell_at(&anchored, CellUnit::Cell));
    let sel = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(sel.cursor, sel.anchor);

    // -- Exec & Check: the same cell again changes nothing.
    assert!(
        !scroll.drag_cell_at(&anchored, CellUnit::Cell),
        "a repeat drag is a no-op"
    );
    Ok(())
}

#[test]
fn test_press_and_drag_at_gutter_columns_anchor_content() -> Result<()> {
    // -- Setup & Fixtures: a tail-following pane of user lines whose lane head
    // takes the first two columns of every row.
    let store = store_of(10);
    let mut scroll = scroll_over(&store);
    let gutter_press = press(&store, &scroll, 0, 2)?;
    let gutter_drag = press(&store, &scroll, 1, 5)?;

    // -- Exec: a press on the gutter of the third row.
    assert!(scroll.press_cell_at(&gutter_press, CellUnit::Cell, false));

    // -- Check: the anchor is the row's first content column.
    let sel = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.plan_row, 2);
    assert_eq!(sel.anchor.column, 2, "the row's first content column");
    assert_eq!(sel.cursor, sel.anchor);

    // -- Exec: a drag on the gutter of a lower row.
    assert!(scroll.drag_cell_at(&gutter_drag, CellUnit::Cell));

    // -- Check: the cursor names that row's first content column too.
    let sel = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 2);
    assert_eq!(sel.cursor.plan_row, 5);
    assert_eq!(sel.cursor.column, 2, "the row's first content column");

    // -- Exec: a triple click on the gutter of the anchored row.
    assert!(scroll.press_cell_at(&gutter_press, CellUnit::Row, false));

    // -- Check: the row selection opens on the content and reaches the row's edge.
    let sel = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(sel.anchor.column, 2);
    assert_eq!(sel.cursor.column, ROW_WIDTH - 1);
    Ok(())
}

#[test]
fn test_scroll_state_drag_cell_at_without_a_selection_changes_nothing() -> Result<()> {
    // -- Setup & Fixtures: five scrollable rows with no selection active.
    let store = store_of(5);
    let mut scroll = scroll_over(&store);
    let dragged = press(&store, &scroll, 5, 2)?;

    // -- Exec & Check: a drag with nothing anchored has nothing to extend.
    assert!(!scroll.drag_cell_at(&dragged, CellUnit::Cell));
    assert!(scroll.cell_selection.is_none());

    // -- Exec & Check: with no plan at all no point names a cell either.
    let empty = ScrollState {
        transcript_area: Rect::new(0, 0, 80, 20),
        ..Default::default()
    };
    assert!(empty.hit_test(&TranscriptStore::default(), 5, 0).is_none());
    Ok(())
}
