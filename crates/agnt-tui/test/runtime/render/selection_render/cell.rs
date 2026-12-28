//! The mouse selection's highlight: its per-cell column ranges, the window clipping
//! that keeps them on the painted rows, and the pane's paint of them in every input
//! mode (Q2), with the keyboard's row highlight left as it was (Q4).

// region:    --- Modules

#[path = "cell/gutter.rs"]
mod gutter;

// endregion: --- Modules

use super::*;

use crate::interaction::input::TerminalEvent;
use crate::state::InputMode;
use crate::state::TranscriptStore;
use crate::state::selection::{CellAnchor, CellSelection, TranscriptSelection};
use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

// ---------------------------------------------------------------------------
// The per-cell paint over a buffer row
// ---------------------------------------------------------------------------

/// A mouse selection running from `(anchor_row, anchor_column)` to
/// `(cursor_row, cursor_column)` on one content entry.
fn cell_selection(
    anchor_row: usize,
    anchor_column: usize,
    cursor_row: usize,
    cursor_column: usize,
) -> CellSelection {
    CellSelection {
        anchor: CellAnchor {
            entry_id: 0,
            plan_row: anchor_row,
            column: anchor_column,
        },
        cursor: CellAnchor {
            entry_id: 0,
            plan_row: cursor_row,
            column: cursor_column,
        },
    }
}

/// Assert that only the inclusive `columns` of buffer row `row_y` carry the
/// highlight.
fn assert_row_columns(buf: &Buffer, area: Rect, row_y: u16, columns: (u16, u16)) -> Result<()> {
    for x in area.x..area.x + area.width {
        let cell = buf.cell((x, row_y)).ok_or("cell should be in range")?;
        let selected = (columns.0..=columns.1).contains(&x);
        assert_eq!(
            cell.bg == Color::Blue,
            selected,
            "row {row_y} col {x}: the selection background should be {selected}"
        );
    }
    Ok(())
}

#[test]
fn apply_cell_selection_highlight_styles_only_the_selected_columns() -> Result<()> {
    // -- Setup & Fixtures: a selection from row 1 column 2 to row 3 column 1 of a
    // five-column row.
    let area = Rect::new(0, 0, 5, 5);
    let mut buf = make_test_buffer(5, 5)?;
    let theme = TuiTheme::default();
    let window = paint_window(&theme, 0, 5, 0);
    let selection = cell_selection(1, 2, 3, 1);

    // -- Exec
    RuntimeCoordinator::apply_cell_selection_highlight(
        &mut buf,
        area,
        &selection,
        &TranscriptStore::default(),
        &window,
        TEST_SELECTION_STYLE,
    );

    // -- Check: the first row runs from its anchor column to the right edge, the
    // middle row spans the row, and the last runs from the left edge to its cursor.
    assert_row_not_highlighted(&buf, area, 0)?;
    assert_row_columns(&buf, area, 1, (2, 4))?;
    assert_row_columns(&buf, area, 2, (0, 4))?;
    assert_row_columns(&buf, area, 3, (0, 1))?;
    assert_row_not_highlighted(&buf, area, 4)?;
    Ok(())
}

#[test]
fn apply_cell_selection_highlight_single_row_takes_only_its_range() -> Result<()> {
    // -- Setup & Fixtures: a selection that opens and closes on one row.
    let area = Rect::new(0, 0, 5, 5);
    let mut buf = make_test_buffer(5, 5)?;
    let theme = TuiTheme::default();
    let window = paint_window(&theme, 0, 5, 0);
    let selection = cell_selection(2, 1, 2, 3);

    // -- Exec
    RuntimeCoordinator::apply_cell_selection_highlight(
        &mut buf,
        area,
        &selection,
        &TranscriptStore::default(),
        &window,
        TEST_SELECTION_STYLE,
    );

    // -- Check: only the cells between the two ends of that row carry the style.
    assert_row_not_highlighted(&buf, area, 0)?;
    assert_row_not_highlighted(&buf, area, 1)?;
    assert_row_columns(&buf, area, 2, (1, 3))?;
    assert_row_not_highlighted(&buf, area, 3)?;
    assert_row_not_highlighted(&buf, area, 4)?;
    Ok(())
}

#[test]
fn apply_cell_selection_highlight_reads_a_reversed_selection_the_same() -> Result<()> {
    // -- Setup & Fixtures: a selection whose cursor sits above its anchor.
    let area = Rect::new(0, 0, 5, 5);
    let mut buf = make_test_buffer(5, 5)?;
    let theme = TuiTheme::default();
    let window = paint_window(&theme, 0, 5, 0);
    let selection = cell_selection(3, 1, 1, 2);

    // -- Exec
    RuntimeCoordinator::apply_cell_selection_highlight(
        &mut buf,
        area,
        &selection,
        &TranscriptStore::default(),
        &window,
        TEST_SELECTION_STYLE,
    );

    // -- Check: the two ends are read in order, so the painting matches the forward
    // selection cell for cell.
    assert_row_not_highlighted(&buf, area, 0)?;
    assert_row_columns(&buf, area, 1, (2, 4))?;
    assert_row_columns(&buf, area, 2, (0, 4))?;
    assert_row_columns(&buf, area, 3, (0, 1))?;
    assert_row_not_highlighted(&buf, area, 4)?;
    Ok(())
}

#[test]
fn apply_cell_selection_highlight_clips_to_the_visible_window() -> Result<()> {
    // -- Setup & Fixtures: a selection over ten rows while the window shows rows 3
    // and 4 only.
    let area = Rect::new(0, 0, 5, 5);
    let mut buf = make_test_buffer(5, 5)?;
    let theme = TuiTheme::default();
    let window = paint_window(&theme, 3, 2, 0);
    let selection = cell_selection(0, 1, 9, 2);

    // -- Exec
    RuntimeCoordinator::apply_cell_selection_highlight(
        &mut buf,
        area,
        &selection,
        &TranscriptStore::default(),
        &window,
        TEST_SELECTION_STYLE,
    );

    // -- Check: the two visible rows are middle rows, so they span the row width on
    // the buffer rows the window placed them on; the rest of the buffer is untouched.
    assert_row_columns(&buf, area, 0, (0, 4))?;
    assert_row_columns(&buf, area, 1, (0, 4))?;
    assert_row_not_highlighted(&buf, area, 2)?;
    assert_row_not_highlighted(&buf, area, 3)?;
    assert_row_not_highlighted(&buf, area, 4)?;
    Ok(())
}

#[test]
fn apply_cell_selection_highlight_rides_the_paint_windows_top_padding() -> Result<()> {
    // -- Setup & Fixtures: content rows 0 and 1 painted at buffer rows 2 and 3.
    let area = Rect::new(0, 0, 5, 5);
    let mut buf = make_test_buffer(5, 5)?;
    let theme = TuiTheme::default();
    let window = paint_window(&theme, 0, 2, 2);
    let selection = cell_selection(0, 1, 1, 3);

    // -- Exec
    RuntimeCoordinator::apply_cell_selection_highlight(
        &mut buf,
        area,
        &selection,
        &TranscriptStore::default(),
        &window,
        TEST_SELECTION_STYLE,
    );

    // -- Check: the two content rows ride the padding with their own column ranges,
    // and the padding rows above them stay unpainted.
    assert_row_not_highlighted(&buf, area, 0)?;
    assert_row_not_highlighted(&buf, area, 1)?;
    assert_row_columns(&buf, area, 2, (1, 4))?;
    assert_row_columns(&buf, area, 3, (0, 3))?;
    assert_row_not_highlighted(&buf, area, 4)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// The highlight through the pane
// ---------------------------------------------------------------------------

/// The pane's columns and rows for the end-to-end checks.
const PANE_COLUMNS: u16 = 40;
const PANE_ROWS: u16 = 12;

/// Render the transcript pane of `coord`: the list area is the content area inset
/// by one column an edge, as the coordinator lays it out.
fn render_pane(
    coord: &mut RuntimeCoordinator,
    columns: u16,
    rows: u16,
) -> Result<Terminal<TestBackend>> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows))?;
    let content = Rect::new(0, 0, columns, rows);
    let list = Rect {
        width: columns.saturating_sub(2),
        ..content
    };
    let drawn = terminal.draw(|frame| {
        let mut rendered_scroll_offset = None;
        coord.render_transcript_pane(frame, content, list, false, 0, &mut rendered_scroll_offset);
    });
    if let Err(never) = drawn {
        match never {}
    }
    Ok(terminal)
}

/// Background of the cell at `(x, y)` in the rendered buffer.
fn pane_cell_bg(terminal: &Terminal<TestBackend>, x: u16, y: u16) -> Option<Color> {
    terminal.backend().buffer()[(x, y)].style().bg
}

/// A coordinator over enough transcript rows to fill the pane — so the paint centres
/// nothing and plan row 0 lands on the first screen row — measured at the pane's row
/// width.
fn pane_coordinator(mode: InputMode) -> Result<RuntimeCoordinator> {
    let mut coord = RuntimeCoordinator::new(PANE_COLUMNS, PANE_ROWS, None);
    coord.state.input.mode = mode;
    for index in 0..PANE_ROWS {
        coord
            .state
            .transcript
            .push_entry(TranscriptEntry::Message(MessageEntry {
                role: MessageRole::User,
                markdown: format!("line {index}"),
                timestamp_millis: None,
                model: None,
                agent: None,
            }));
    }
    coord
        .state
        .transcript
        .rebuild_memo(usize::from(PANE_COLUMNS - 2));
    coord.state.scroll.transcript_area = Rect::new(0, 0, PANE_COLUMNS, PANE_ROWS);
    coord.state.scroll.total_visual_rows = coord.state.transcript.total_visual_rows();
    // The pane is rendered at scroll-top, so the tail-follow is off: it would pin the
    // keyboard's row cursor to the last row.
    coord.state.scroll.following_tail = false;
    Ok(coord)
}

/// WHEN a mouse selection exists, THEN the pane styles its columns in every input
/// mode (Q2), and no cell outside them.
#[test]
fn cell_selection_highlight_paints_in_every_input_mode() -> Result<()> {
    // -- Setup & Fixtures: the highlight colour the coordinator paints with.
    let highlight = TuiTheme::default().selection_bg.bg;

    // -- Exec & Check: one pane per mode, the same press and drag on its first row.
    for mode in [InputMode::Insert, InputMode::Normal, InputMode::Visual] {
        let mut coord = pane_coordinator(mode)?;
        coord.handle_terminal_event(TerminalEvent::Press {
            column: 3,
            row: 0,
            shift: false,
        });
        coord.handle_terminal_event(TerminalEvent::Drag { column: 7, row: 0 });
        let terminal = render_pane(&mut coord, PANE_COLUMNS, PANE_ROWS)?;

        for x in 0..PANE_COLUMNS - 2 {
            let selected = (3..=7).contains(&x);
            assert_eq!(
                pane_cell_bg(&terminal, x, 0) == highlight,
                selected,
                "{mode:?}: screen col {x} should be selected: {selected}"
            );
        }
        for y in 1..PANE_ROWS {
            for x in 0..PANE_COLUMNS - 2 {
                assert!(
                    pane_cell_bg(&terminal, x, y) != highlight,
                    "{mode:?}: screen row {y} col {x} is outside the selection"
                );
            }
        }
    }
    Ok(())
}

/// WHEN a mouse selection sits on the plan's first row under the boot chrome, THEN
/// no chrome row is styled.
#[test]
fn cell_selection_highlight_paints_no_chrome_row() -> Result<()> {
    // -- Setup & Fixtures: the session's banner above the plan, and a first render so
    // the pane has told the scroll domain where the chrome ends.
    let highlight = TuiTheme::default().selection_bg.bg;
    let mut coord = pane_coordinator(InputMode::Normal)?;
    coord.state.show_startup_logo();
    let _ = render_pane(&mut coord, PANE_COLUMNS, PANE_ROWS)?;
    let chrome_rows = coord.state.scroll.chrome_rows;
    assert!(chrome_rows > 0, "the fixture shows the session's banner");

    // -- Exec: a press and drag on the plan's first row, under the chrome.
    let first_plan_row = u16::try_from(chrome_rows)?;
    coord.handle_terminal_event(TerminalEvent::Press {
        column: 3,
        row: first_plan_row,
        shift: false,
    });
    coord.handle_terminal_event(TerminalEvent::Drag {
        column: 7,
        row: first_plan_row,
    });
    let terminal = render_pane(&mut coord, PANE_COLUMNS, PANE_ROWS)?;

    // -- Check: the chrome rows carry no highlight, the plan row carries its columns.
    for y in 0..first_plan_row {
        for x in 0..PANE_COLUMNS - 2 {
            assert!(
                pane_cell_bg(&terminal, x, y) != highlight,
                "chrome row {y} col {x} names no selection"
            );
        }
    }
    for x in 0..PANE_COLUMNS - 2 {
        let selected = (3..=7).contains(&x);
        assert_eq!(
            pane_cell_bg(&terminal, x, first_plan_row) == highlight,
            selected,
            "plan row col {x} should be selected: {selected}"
        );
    }
    Ok(())
}

/// WHEN the keyboard's Visual selection is the active one, THEN the row-based
/// highlight paints the whole row as it did before (Q4).
#[test]
fn visual_row_highlight_paints_the_whole_row_as_before() -> Result<()> {
    // -- Setup & Fixtures: a Visual-mode surface with a row selection on the first
    // content row.
    let highlight = TuiTheme::default()
        .selection_bg
        .bg
        .ok_or("selection bg should be set")?;
    let mut coord = pane_coordinator(InputMode::Visual)?;
    coord.state.scroll.selection = Some(TranscriptSelection::new(0));

    // -- Exec
    let terminal = render_pane(&mut coord, PANE_COLUMNS, PANE_ROWS)?;

    // -- Check: every column of that row is highlighted, and no other row is.
    for x in 0..PANE_COLUMNS - 2 {
        assert_eq!(
            pane_cell_bg(&terminal, x, 0),
            Some(highlight),
            "the row highlight covers col {x}"
        );
    }
    for y in 1..PANE_ROWS {
        for x in 0..PANE_COLUMNS - 2 {
            assert!(
                pane_cell_bg(&terminal, x, y) != Some(highlight),
                "row {y} col {x} is outside the row selection"
            );
        }
    }
    Ok(())
}
