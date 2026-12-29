//! The mouse selection's highlight over the lane head: the selection styles a
//! covered row's content columns only, so no gutter cell wears the highlight on
//! any row — the first, the middle, and the last alike.

use super::*;

use agnt_render::transcript::entry::ToolEntry;
use agnt_render::transcript::ir::ToolName;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::ToolCall;

// ---------------------------------------------------------------------------
// The gutter-exclusion fixtures
// ---------------------------------------------------------------------------

/// The pane columns and rows the gutter fixtures paint into: eight plan rows, so
/// the pane bottom-aligns nothing and plan row 0 lands on screen row 0.
const GUTTER_COLUMNS: u16 = 40;
const GUTTER_ROWS: u16 = 8;

/// A coordinator over a three-line user turn and a bare tool call, measured at the
/// pane's row width: the user block spans rows 0..=4 with its rail on columns 0
/// and 1, the pair's spacer sits on row 5, the tool call's name row on row 6 with
/// its cursor slot, marker, and status glyph on columns 0..=5, and the arrowed
/// payload row on row 7 with the arrow in the status column.
fn gutter_coordinator() -> Result<RuntimeCoordinator> {
    let mut coord = RuntimeCoordinator::new(GUTTER_COLUMNS, GUTTER_ROWS, None);
    coord
        .state
        .transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::User,
            markdown: "first user line\nsecond user line\nthird user line".to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    coord
        .state
        .transcript
        .push_entry(TranscriptEntry::Tool(ToolEntry {
            call: ToolCall::new(
                ToolName("read".to_string()),
                agnt_runtime::tools::handler::ToolSource::Unknown,
                "{}",
            ),
            preview: None,
            result: None,
            status: ItemStatus::InProgress,
            elapsed_millis: None,
            requested_seconds: None,
        }));
    coord
        .state
        .transcript
        .rebuild_memo(usize::from(GUTTER_COLUMNS - 2));
    coord.state.scroll.transcript_area = Rect::new(0, 0, GUTTER_COLUMNS, GUTTER_ROWS);
    coord.state.scroll.total_visual_rows = coord.state.transcript.total_visual_rows();
    // The pane paints at scroll-top, so the tail-follow is off.
    coord.state.scroll.following_tail = false;

    // -- Check: the plan rows and the head columns the tests below name.
    assert_eq!(coord.state.transcript.total_visual_rows(), 8);
    assert_eq!(coord.state.transcript.row_head_columns(0), Some(2));
    assert_eq!(coord.state.transcript.row_head_columns(5), Some(0));
    assert_eq!(coord.state.transcript.row_head_columns(6), Some(6));
    assert_eq!(coord.state.transcript.row_head_columns(7), Some(4));
    Ok(coord)
}

/// Render the fixture's pane at exactly the plan's height, so no bottom-align
/// padding moves a plan row off its screen row.
fn render_gutter_pane(coord: &mut RuntimeCoordinator) -> Result<Terminal<TestBackend>> {
    render_pane(coord, GUTTER_COLUMNS, GUTTER_ROWS)
}

/// Assert that the highlight covers exactly `selected` on screen row `y`, across
/// the pane's columns.
fn assert_highlight_row(
    terminal: &Terminal<TestBackend>,
    y: u16,
    selected: Option<(u16, u16)>,
) -> Result<()> {
    let highlight = TuiTheme::default().selection_bg.bg;
    for x in 0..GUTTER_COLUMNS - 2 {
        let covered = selected.is_some_and(|(from, to)| (from..=to).contains(&x));
        assert_eq!(
            pane_cell_bg(terminal, x, y) == highlight,
            covered,
            "screen row {y} col {x}: the highlight should cover {selected:?}"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The highlight excludes the lane head
// ---------------------------------------------------------------------------

/// WHEN a mouse selection opens in the first covered row's rail column, THEN that
/// row SHALL wear the highlight on its content columns only.
#[test]
fn test_cell_highlight_excludes_gutter_on_first_row() -> Result<()> {
    // -- Setup & Fixtures: a press in the first row's rail, dragged down to row 3.
    let mut coord = gutter_coordinator()?;
    coord.handle_terminal_event(TerminalEvent::Press {
        column: 0,
        row: 0,
        shift: false,
    });
    coord.handle_terminal_event(TerminalEvent::Drag { column: 20, row: 3 });

    // -- Exec
    let terminal = render_gutter_pane(&mut coord)?;

    // -- Check: the rail columns keep the base style on every covered row, and the
    // content columns wear the highlight.
    assert_highlight_row(&terminal, 0, Some((2, 37)))?;
    assert_highlight_row(&terminal, 1, Some((2, 37)))?;
    assert_highlight_row(&terminal, 2, Some((2, 37)))?;
    assert_highlight_row(&terminal, 3, Some((2, 20)))?;
    assert_highlight_row(&terminal, 4, None)?;
    assert_highlight_row(&terminal, 5, None)?;
    assert_highlight_row(&terminal, 6, None)?;
    assert_highlight_row(&terminal, 7, None)?;
    Ok(())
}

/// WHEN a mouse selection covers rows between its two ends, THEN every middle row
/// SHALL open on its own first content column — the user rail on column 2, the
/// spacer on column 0, the tool head on column 6.
#[test]
fn test_cell_highlight_excludes_gutter_on_middle_rows() -> Result<()> {
    // -- Setup & Fixtures: a press on the first row's content, dragged down to the
    // tool call's head on row 6.
    let mut coord = gutter_coordinator()?;
    coord.handle_terminal_event(TerminalEvent::Press {
        column: 20,
        row: 0,
        shift: false,
    });
    coord.handle_terminal_event(TerminalEvent::Drag { column: 0, row: 6 });

    // -- Exec
    let terminal = render_gutter_pane(&mut coord)?;

    // -- Check: no middle row styles its head, and the two ends follow the drag.
    assert_highlight_row(&terminal, 0, Some((20, 37)))?;
    assert_highlight_row(&terminal, 1, Some((2, 37)))?;
    assert_highlight_row(&terminal, 2, Some((2, 37)))?;
    assert_highlight_row(&terminal, 3, Some((2, 37)))?;
    assert_highlight_row(&terminal, 4, Some((2, 37)))?;
    assert_highlight_row(&terminal, 5, Some((0, 37)))?;
    assert_highlight_row(&terminal, 6, Some((6, 6)))?;
    assert_highlight_row(&terminal, 7, None)?;
    Ok(())
}

/// WHEN the pointer ends inside the last covered row's head, THEN that row SHALL
/// keep its slot, marker, and status glyph in the base style and style only its
/// first content column.
#[test]
fn test_cell_highlight_excludes_gutter_on_last_row() -> Result<()> {
    // -- Setup & Fixtures: a press on the second row's content, dragged into the
    // tool call's head.
    let mut coord = gutter_coordinator()?;
    coord.handle_terminal_event(TerminalEvent::Press {
        column: 8,
        row: 1,
        shift: false,
    });
    coord.handle_terminal_event(TerminalEvent::Drag { column: 3, row: 6 });

    // -- Exec
    let terminal = render_gutter_pane(&mut coord)?;

    // -- Check: the last row's head columns 0..=5 stay unhighlighted.
    assert_highlight_row(&terminal, 0, None)?;
    assert_highlight_row(&terminal, 1, Some((8, 37)))?;
    assert_highlight_row(&terminal, 2, Some((2, 37)))?;
    assert_highlight_row(&terminal, 3, Some((2, 37)))?;
    assert_highlight_row(&terminal, 4, Some((2, 37)))?;
    assert_highlight_row(&terminal, 5, Some((0, 37)))?;
    assert_highlight_row(&terminal, 6, Some((6, 6)))?;
    assert_highlight_row(&terminal, 7, None)?;
    Ok(())
}
