//! The hit-test and the cell-selection entry point: a terminal point resolved
//! against the scroll geometry the last frame left and the store's frame plan.

use super::*;

use ratatui::layout::Rect;

use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;

use crate::state::{PaneFocus, ScrollState, TranscriptStore};

// region:    --- Test Support

/// The pane width a test frame gives the transcript content area.
const PANE_WIDTH: u16 = 80;

/// The row width the pane paints at: the content area less the scrollbar's two
/// columns.
const ROW_WIDTH: usize = 78;

/// One user message entry carrying `text`.
fn user_line(text: &str) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role: MessageRole::User,
        markdown: text.to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

/// A store of one user message per line, measured at the pane's row width.
fn store_of(lines: &[&str]) -> TranscriptStore {
    let mut store = TranscriptStore::default();
    for text in lines {
        store.push_entry(user_line(text));
    }
    store.rebuild_memo(ROW_WIDTH);
    store
}

/// `count` numbered user lines in a store measured at the pane's row width.
fn store_of_count(count: usize) -> TranscriptStore {
    let lines: Vec<String> = (0..count).map(|index| format!("line {index}")).collect();
    let borrowed: Vec<&str> = lines.iter().map(String::as_str).collect();
    store_of(&borrowed)
}

/// A scroll state whose pane covers the transcript from row 0.
fn scroll_over(store: &TranscriptStore) -> ScrollState {
    ScrollState {
        transcript_area: Rect::new(0, 0, PANE_WIDTH, 20),
        total_visual_rows: store.total_visual_rows(),
        following_tail: false,
        ..Default::default()
    }
}

/// The plan row of entry `index`'s first content row: the user block's bled margin
/// row stands ahead of its prose.
fn content_row(store: &TranscriptStore, index: usize) -> Result<usize> {
    let block = store
        .frame_plan()
        .entry(index)
        .ok_or("the entry has a planned block")?;
    Ok(block.rect.row + 1)
}

// endregion: --- Test Support

#[test]
fn test_hit_test_names_the_entry_plan_row_and_column() -> Result<()> {
    // -- Setup & Fixtures: three user lines, the pane showing them from row 0.
    let store = store_of_count(3);
    let scroll = scroll_over(&store);
    let row = content_row(&store, 1)?;

    // -- Exec
    let hit = scroll
        .hit_test(&store, 5, u16::try_from(row)?)
        .ok_or("the point is inside the pane")?;

    // -- Check: the entry, its stable identity, the plan row, and the cell column.
    assert_eq!(hit.entry, 1);
    assert_eq!(
        hit.entry_id,
        store.entry_version(1).ok_or("entry 1 has an identity")?.id
    );
    assert_eq!(hit.plan_row, row);
    assert_eq!(hit.column, 5, "the cell column within the row");
    Ok(())
}

#[test]
fn test_hit_test_rejects_points_outside_the_pane_and_on_chrome() -> Result<()> {
    // -- Setup & Fixtures: three user lines in an 80-column pane.
    let store = store_of_count(3);
    let mut scroll = scroll_over(&store);

    // -- Exec & Check: outside the pane, on either axis.
    assert!(
        scroll.hit_test(&store, PANE_WIDTH, 0).is_none(),
        "right of the pane"
    );
    assert!(scroll.hit_test(&store, 5, 20).is_none(), "below the pane");

    // -- Exec & Check: the scrollable surface's first row is the boot chrome's.
    scroll.chrome_rows = 1;
    assert!(
        scroll.hit_test(&store, 5, 0).is_none(),
        "the boot chrome names no transcript entry"
    );
    let hit = scroll
        .hit_test(&store, 5, 1)
        .ok_or("the row below the chrome names an entry")?;
    assert_eq!(hit.plan_row, 0, "the chrome row precedes the plan's rows");

    // -- Exec & Check: a store that has measured no width has no plan to resolve.
    assert!(
        scroll.hit_test(&TranscriptStore::default(), 5, 1).is_none(),
        "no plan, no cell"
    );
    Ok(())
}

#[test]
fn test_hit_test_resolves_a_gutter_column_to_the_content() -> Result<()> {
    // -- Setup & Fixtures: a user line, whose lane head takes the first two columns.
    let store = store_of_count(1);
    let scroll = scroll_over(&store);

    // -- Exec & Check: every gutter column names the row's first content column.
    for column in 0..2u16 {
        let hit = scroll
            .hit_test(&store, column, 0)
            .ok_or("the gutter is inside the pane")?;
        assert_eq!(hit.column, 2, "gutter column {column}");
        assert_eq!(hit.plan_row, 0);
        assert_eq!(hit.entry, 0);
    }
    Ok(())
}

#[test]
fn test_cell_hit_gutter_columns_resolve_to_content() -> Result<()> {
    // -- Setup & Fixtures: a user line whose head takes the first two columns and
    // whose content opens on a word.
    let store = store_of(&["word tail"]);
    let scroll = scroll_over(&store);
    let row = u16::try_from(content_row(&store, 0)?)?;

    // -- Exec & Check: a hit on either gutter column names a content column and
    // answers each unit inside the content.
    for column in 0..2u16 {
        let hit = scroll
            .hit_test(&store, column, row)
            .ok_or("the gutter is inside the pane")?;
        assert_eq!(hit.column, 2, "gutter column {column}");
        assert_eq!(
            hit.unit_range(CellUnit::Cell),
            (2, 3),
            "one press names the first content cell"
        );
        assert_eq!(
            hit.unit_range(CellUnit::Word),
            (2, 6),
            "two presses name the word run"
        );
        assert_eq!(
            hit.unit_range(CellUnit::Row),
            (2, ROW_WIDTH),
            "three presses open on the content and reach the row's edge"
        );
    }
    Ok(())
}

#[test]
fn test_hit_test_resolves_a_covered_cell_to_its_anchor_column() -> Result<()> {
    // -- Setup & Fixtures: a row whose second content column is a wide ideograph:
    // the user lane's two head columns, then 'a', then the glyph across two columns.
    let store = store_of(&["a界b"]);
    let scroll = scroll_over(&store);
    let row = u16::try_from(content_row(&store, 0)?)?;

    // -- Exec
    let anchored = scroll
        .hit_test(&store, 3, row)
        .ok_or("the glyph's own column")?;
    let covered = scroll
        .hit_test(&store, 4, row)
        .ok_or("the glyph's covered column")?;

    // -- Check: both columns name the glyph's anchor column.
    assert_eq!(anchored.column, 3);
    assert_eq!(covered.column, 3, "a covered cell names its anchor");
    Ok(())
}

#[test]
fn test_hit_test_unit_range_covers_the_cell_the_word_and_the_row() -> Result<()> {
    // -- Setup & Fixtures: a word that opens the row's content, after the gutter.
    let store = store_of(&["word tail"]);
    let scroll = scroll_over(&store);
    let row = u16::try_from(content_row(&store, 0)?)?;
    let hit = scroll.hit_test(&store, 3, row).ok_or("a cell of the row")?;

    // -- Exec & Check: the range grows with the unit the press matched (Q1).
    assert_eq!(
        hit.unit_range(CellUnit::Cell),
        (3, 4),
        "one press names one cell"
    );
    assert_eq!(
        hit.unit_range(CellUnit::Word),
        (2, 6),
        "two presses name the word run"
    );
    assert_eq!(
        hit.unit_range(CellUnit::Row),
        (2, ROW_WIDTH),
        "three presses name the row's content"
    );
    Ok(())
}

#[test]
fn test_select_cell_at_starts_and_extends_the_selection() -> Result<()> {
    // -- Setup & Fixtures: a tail-following pane focused on the input.
    let store = store_of_count(10);
    let mut scroll = scroll_over(&store);
    scroll.pane_focus = PaneFocus::Input;
    scroll.following_tail = true;
    assert!(scroll.selection.is_none() && scroll.cell_selection.is_none());
    let press = scroll.hit_test(&store, 5, 2).ok_or("a cell of the pane")?;
    let dragged = scroll.hit_test(&store, 7, 6).ok_or("a cell of the pane")?;

    // -- Exec: a press on the third row.
    let changed = scroll.press_cell_at(&press, CellUnit::Cell, false);

    // -- Check: the transcript takes the focus, the tail clears, and the selection
    // anchors on the cell under the pointer.
    assert!(changed);
    assert_eq!(scroll.pane_focus, PaneFocus::Transcript);
    assert!(!scroll.following_tail);
    assert!(
        scroll.selection.is_none(),
        "the mouse selection is its own state (Q2)"
    );
    let selection = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(selection.anchor.plan_row, 2);
    assert_eq!(selection.anchor.column, 5);
    assert_eq!(selection.cursor, selection.anchor);

    // -- Exec: a drag further down.
    assert!(scroll.drag_cell_at(&dragged, CellUnit::Cell));

    // -- Check: the anchor stays and the cursor follows the pointer.
    let selection = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(selection.anchor.plan_row, 2);
    assert_eq!(selection.anchor.column, 5);
    assert_eq!(selection.cursor.plan_row, 6);
    assert_eq!(selection.cursor.column, 7);

    // -- Exec & Check: the same cell again changes nothing.
    assert!(
        !scroll.drag_cell_at(&dragged, CellUnit::Cell),
        "a repeat drag is a no-op"
    );

    // -- Exec & Check: a press replaces the selection, and a second press on the
    // same cell replaces it with the same cells, which changes nothing.
    assert!(scroll.press_cell_at(&press, CellUnit::Cell, false));
    assert_eq!(
        scroll
            .cell_selection
            .ok_or("a selection should exist")?
            .cursor,
        press.anchor_at(press.column),
        "a fresh press drops the drag's cursor"
    );
    assert!(!scroll.press_cell_at(&press, CellUnit::Cell, false));
    Ok(())
}

#[test]
fn test_press_cell_at_word_and_row_units_cover_their_runs() -> Result<()> {
    // -- Setup & Fixtures: a row whose content opens with a word.
    let store = store_of(&["word tail"]);
    let row = u16::try_from(content_row(&store, 0)?)?;

    // -- Exec: a double click on the word.
    let mut word = scroll_over(&store);
    let hit = word.hit_test(&store, 3, row).ok_or("a cell of the row")?;
    assert!(word.press_cell_at(&hit, CellUnit::Word, false));

    // -- Check: the selection spans the word run, anchor first and cursor last.
    let selection = word.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(selection.anchor.column, 2, "the run's first column");
    assert_eq!(selection.cursor.column, 5, "the run's last column");

    // -- Exec: a triple click on the row.
    let mut whole = scroll_over(&store);
    assert!(whole.press_cell_at(&hit, CellUnit::Row, false));

    // -- Check: the selection spans the row's content, gutter excluded.
    let selection = whole.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(selection.anchor.column, 2, "the row's first content column");
    assert_eq!(
        selection.cursor.column,
        ROW_WIDTH - 1,
        "the row's last column"
    );
    Ok(())
}

#[test]
fn test_press_cell_at_with_extend_keeps_the_anchor() -> Result<()> {
    // -- Setup & Fixtures: a selection anchored on the first row's fifth column.
    let store = store_of_count(10);
    let mut scroll = scroll_over(&store);
    let anchor_hit = scroll.hit_test(&store, 5, 0).ok_or("a cell of the pane")?;
    let extend_hit = scroll.hit_test(&store, 9, 4).ok_or("a cell of the pane")?;
    assert!(scroll.press_cell_at(&anchor_hit, CellUnit::Cell, false));

    // -- Exec: a Shift press on another row.
    assert!(scroll.press_cell_at(&extend_hit, CellUnit::Cell, true));

    // -- Check: the anchor stays and the selection reaches the pressed cell (Q21).
    let selection = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(selection.anchor.plan_row, 0);
    assert_eq!(selection.anchor.column, 5);
    assert_eq!(selection.cursor.plan_row, 4);
    assert_eq!(selection.cursor.column, 9);
    Ok(())
}

#[test]
fn test_cell_selection_anchors_to_content_across_scroll_and_streaming() -> Result<()> {
    // -- Setup & Fixtures: a selection on the second of three lines.
    let mut store = store_of_count(3);
    let mut scroll = scroll_over(&store);
    let row = u16::try_from(content_row(&store, 1)?)?;
    let hit = scroll
        .hit_test(&store, 5, row)
        .ok_or("a cell of the pane")?;
    assert!(scroll.press_cell_at(&hit, CellUnit::Cell, false));
    let anchored = scroll.cell_selection.ok_or("a selection should exist")?;
    let entry_id = store.entry_version(1).ok_or("entry 1 has an identity")?.id;
    assert_eq!(anchored.anchor.entry_id, entry_id);
    assert_eq!(anchored.anchor.plan_row, usize::from(row));

    // -- Exec: the transcript scrolls and the frame re-syncs.
    scroll.scroll_offset = 1;
    scroll.sync_after_render(store.total_visual_rows());

    // -- Check: the anchor still names the same content cells.
    let scrolled = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(scrolled.anchor, anchored.anchor);

    // -- Exec: a record streams in and the frame re-measures.
    store.push_entry(user_line("line 3"));
    store.rebuild_memo(ROW_WIDTH);

    // -- Check: the anchor's row still belongs to the entry it anchored on.
    let streamed = scroll.cell_selection.ok_or("a selection should exist")?;
    assert_eq!(streamed.anchor, anchored.anchor);
    let entry = store
        .entry_at_visual_row(streamed.anchor.plan_row)
        .ok_or("the anchored row still names an entry")?;
    assert_eq!(entry, 1);
    assert_eq!(
        store
            .entry_version(entry)
            .ok_or("the entry has an identity")?
            .id,
        entry_id
    );
    Ok(())
}

#[test]
fn test_clear_selection_clears_both_models() -> Result<()> {
    // -- Setup & Fixtures: a row selection and a cell selection on the same pane.
    let store = store_of_count(3);
    let mut scroll = scroll_over(&store);
    let hit = scroll.hit_test(&store, 5, 1).ok_or("a cell of the pane")?;
    assert!(scroll.press_cell_at(&hit, CellUnit::Cell, false));
    scroll.selection = Some(TranscriptSelection::new(1));

    // -- Exec
    scroll.clear_selection();

    // -- Check: neither selection survives (Q6).
    assert!(scroll.selection.is_none());
    assert!(scroll.cell_selection.is_none());

    // -- Exec & Check: clearing only the mouse selection leaves the keyboard's (Q14).
    scroll.selection = Some(TranscriptSelection::new(1));
    assert!(scroll.press_cell_at(&hit, CellUnit::Cell, false));
    assert!(scroll.clear_cell_selection());
    assert!(scroll.cell_selection.is_none());
    assert!(scroll.selection.is_some(), "the row selection stays");
    assert!(!scroll.clear_cell_selection(), "nothing left to clear");
    Ok(())
}
