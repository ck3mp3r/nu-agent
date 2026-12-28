//! The mouse copy payload over the lane head: the payload of a covered row opens
//! on that row's first content column, so no gutter cell is copied on any row.

use super::*;

use crate::interaction::input::TerminalEvent;

// ---------------------------------------------------------------------------
// The gutter-exclusion fixtures
// ---------------------------------------------------------------------------

/// A coordinator over a two-line user turn and an assistant line, measured at the
/// pane's row width: the user block spans rows 0..=3 with its rail on columns 0
/// and 1, the pair's spacer sits on row 4, and the assistant line on row 5 with
/// its two blank head columns on 0 and 1.
fn payload_coordinator() -> Result<RuntimeCoordinator> {
    let mut coord = RuntimeCoordinator::new(COPY_COLUMNS, COPY_ROWS, None);
    coord
        .state
        .transcript
        .push_entry(user_entry("first line\nsecond line"));
    coord
        .state
        .transcript
        .push_entry(assistant_entry("alpha beta"));
    coord
        .state
        .transcript
        .rebuild_memo(usize::from(COPY_COLUMNS - 2));
    coord.state.scroll.transcript_area = Rect::new(0, 0, COPY_COLUMNS, COPY_ROWS);

    // -- Check: the plan rows and the head columns the tests below name.
    assert_eq!(coord.state.transcript.total_visual_rows(), 6);
    assert_eq!(coord.state.transcript.row_head_columns(1), Some(2));
    assert_eq!(coord.state.transcript.row_head_columns(3), Some(2));
    assert_eq!(coord.state.transcript.row_head_columns(5), Some(2));
    Ok(coord)
}

// ---------------------------------------------------------------------------
// The payload excludes the lane head
// ---------------------------------------------------------------------------

/// WHEN a mouse drag covers two content rows, THEN each row's payload SHALL open
/// on its own first content column.
#[test]
fn test_cell_payload_excludes_gutter_on_cross_row_drag() -> Result<()> {
    // -- Setup & Fixtures: a drag from the first content row's rail column to the
    // second content row's eighth column.
    let mut coord = payload_coordinator()?;
    coord.state.scroll.cell_selection = Some(CellSelection {
        anchor: CellAnchor {
            entry_id: 0,
            plan_row: 1,
            column: 0,
        },
        cursor: CellAnchor {
            entry_id: 0,
            plan_row: 2,
            column: 8,
        },
    });

    // -- Exec
    let payload = coord
        .state
        .cell_selection_text()
        .ok_or("the rows carry text")?;

    // -- Check: the rail glyph is dropped and a newline separates the two rows.
    assert_eq!(payload, "first line\nsecond");
    assert!(!payload.contains('\u{254e}'), "no rail glyph is copied");
    Ok(())
}

/// WHEN a drag opens or closes inside the lane head, THEN the head columns SHALL
/// contribute no payload text, and a selection of head columns alone SHALL copy
/// nothing.
#[test]
fn test_cell_payload_gutter_start_and_end_drags() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = payload_coordinator()?;

    // -- Exec: a drag opening in the first content row's rail and closing on the
    // user block's closing margin row, which paints nothing but its rail.
    coord.state.scroll.cell_selection = Some(CellSelection {
        anchor: CellAnchor {
            entry_id: 0,
            plan_row: 1,
            column: 0,
        },
        cursor: CellAnchor {
            entry_id: 0,
            plan_row: 3,
            column: 0,
        },
    });
    let payload = coord
        .state
        .cell_selection_text()
        .ok_or("the rows carry text")?;

    // -- Check: both content rows copy whole, and the margin row copies nothing.
    assert_eq!(payload, "first line\nsecond line");
    assert!(!payload.contains('\u{254e}'), "no rail glyph is copied");

    // -- Exec: a drag that opens and closes on one row's rail columns.
    coord.state.scroll.cell_selection = Some(CellSelection {
        anchor: CellAnchor {
            entry_id: 0,
            plan_row: 1,
            column: 0,
        },
        cursor: CellAnchor {
            entry_id: 0,
            plan_row: 1,
            column: 1,
        },
    });
    let rail_only = coord.state.cell_selection_text();

    // -- Check: no content column is covered, so nothing is copied.
    assert_eq!(
        rail_only, None,
        "a selection of head columns covers no painted content"
    );
    Ok(())
}

/// WHEN a triple click selects a whole row, THEN the payload SHALL open on that
/// row's first content column.
#[test]
fn test_cell_payload_triple_click_starts_at_content() -> Result<()> {
    // -- Setup & Fixtures
    let mut coord = payload_coordinator()?;

    // -- Exec: three presses on the first content row's content column.
    for _ in 0..3 {
        coord.handle_terminal_event(TerminalEvent::Press {
            column: 5,
            row: 1,
            shift: false,
        });
    }

    // -- Check: the selection the triple click made names content columns, and the
    // payload opens there.
    let selection = coord
        .state
        .scroll
        .cell_selection
        .ok_or("the triple click selects the row")?;
    assert_eq!(selection.anchor.column, 2, "the row's first content column");
    let payload = coord
        .state
        .cell_selection_text()
        .ok_or("the row carries text")?;
    assert_eq!(payload, "first line");
    Ok(())
}

/// WHEN the copy extracts an assistant row, THEN the payload SHALL hold no space
/// from the lane's blank head columns.
#[test]
fn test_cell_payload_assistant_row_has_no_head_spaces() -> Result<()> {
    // -- Setup & Fixtures: one assistant line, whose head is two blank columns.
    let mut coord = RuntimeCoordinator::new(COPY_COLUMNS, COPY_ROWS, None);
    coord
        .state
        .transcript
        .push_entry(assistant_entry("alpha beta"));
    let list_width = usize::from(COPY_COLUMNS - 2);
    coord.state.transcript.rebuild_memo(list_width);
    coord.state.scroll.transcript_area = Rect::new(0, 0, COPY_COLUMNS, COPY_ROWS);
    assert_eq!(coord.state.transcript.row_head_columns(0), Some(2));

    // -- Exec: a selection over the whole painted width of the row, head included.
    coord.state.scroll.cell_selection = Some(whole_rows(0, 0, list_width - 1));
    let payload = coord
        .state
        .cell_selection_text()
        .ok_or("the row carries text")?;

    // -- Check: the head's blank columns are dropped with the trailing padding.
    assert_eq!(payload, "alpha beta");
    Ok(())
}
