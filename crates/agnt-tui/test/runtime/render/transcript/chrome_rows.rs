//! The boot chrome's rows are the scroll domain's first rows, so every read the
//! store answers translates once: the click, the yank, and the cursor marker name
//! plan rows, never a chrome row.

use super::*;

use crate::state::InputMode;
use crate::state::PaneFocus;
use crate::state::selection::TranscriptSelection;
use agnt_render::transcript::render::RowContext;

/// The pane's columns: two wider than the rows' width.
const COLUMNS: u16 = 60;
/// The pane's height: shorter than the grown transcript, so the pane scrolls.
const ROWS: u16 = 14;
/// The blocks the fixture grows the transcript with.
const BLOCKS: usize = 7;

/// The pane the three reads run against: the session's banner, then a transcript
/// taller than the pane, painted at scroll-top. Returns the coordinator and the
/// rows the chrome holds.
fn pane() -> Result<(RuntimeCoordinator, usize)> {
    let mut coord = RuntimeCoordinator::new(COLUMNS, ROWS, None);
    coord.state.show_startup_logo();
    for index in 1..=BLOCKS {
        coord
            .state
            .transcript
            .push_entry(assistant_entry(&format!("assistant text {index}")));
    }
    let width = usize::from(COLUMNS - 2);
    coord.state.transcript.rebuild_memo(width);
    let chrome_rows = coord
        .state
        .boot_chrome
        .rows(&RowContext::new(width, false, 0))
        .len();
    coord.state.scroll.transcript_area = Rect::new(0, 0, COLUMNS, ROWS);
    let _ = render_transcript_pane_to_backend(&mut coord, COLUMNS, ROWS, false, 0);
    Ok((coord, chrome_rows))
}

/// WHEN a click lands on a boot chrome row, THEN it SHALL name no entry; WHEN it
/// lands on the plan's first row, THEN it SHALL resolve the first entry.
#[test]
fn test_chrome_rows_name_no_entry_and_the_plan_starts_under_them() -> Result<()> {
    // -- Setup & Fixtures
    let (coord, chrome_rows) = pane()?;
    assert!(chrome_rows > 0, "the fixture shows the session's banner");

    // -- Exec & Check: every chrome row resolves to no transcript row.
    for row in 0..chrome_rows {
        let screen_row = u16::try_from(row)?;
        assert_eq!(
            coord.state.scroll.transcript_visual_row(screen_row),
            None,
            "screen row {screen_row} is a chrome row"
        );
    }

    // -- Exec & Check: the row under the chrome is the plan's first, and it names
    // the first entry.
    let first_plan_row = u16::try_from(chrome_rows)?;
    let visual = coord
        .state
        .scroll
        .transcript_visual_row(first_plan_row)
        .ok_or("the row under the chrome is a plan row")?;
    assert_eq!(visual, 0, "the plan's first row is the store's row 0");
    assert_eq!(
        coord.state.transcript.entry_at_visual_row(visual),
        Some(0),
        "the click resolves the first entry"
    );
    Ok(())
}

/// WHEN the selection opens on the banner and runs into the transcript, THEN the
/// yank SHALL copy the plan's rows of that range and no chrome row.
#[test]
fn test_chrome_rows_are_not_yanked() -> Result<()> {
    // -- Setup & Fixtures: the range opens on the banner's first row and closes
    // two rows into the plan.
    let (mut coord, chrome_rows) = pane()?;
    let terminal = render_transcript_pane_to_backend(&mut coord, COLUMNS, ROWS, false, 0);
    let selected_rows = 3usize;
    let mut selection = TranscriptSelection::new(0);
    selection.set_cursor(chrome_rows + selected_rows - 1);
    coord.state.scroll.selection = Some(selection);

    // -- Exec
    let payload = coord
        .state
        .yank_selection_payload()
        .ok_or("the range covers the plan's rows")?;

    // -- Check: the payload is the rows the pane paints under the chrome.
    let painted: Vec<String> = (0..selected_rows)
        .map(|offset| {
            let y = u16::try_from(chrome_rows + offset).unwrap_or(u16::MAX);
            (0..COLUMNS - 2)
                .map(|x| cell_symbol(&terminal, x, y))
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect();
    assert_eq!(
        payload,
        painted.join("\n"),
        "the yank copies the painted rows"
    );
    assert!(
        !payload.contains('┌'),
        "no chrome row travels into the payload: {payload:?}"
    );
    Ok(())
}

/// WHEN the cursor sits on a boot chrome row, THEN the pane SHALL paint no marker;
/// WHEN it sits on the plan's first row, THEN the marker SHALL ride that row, under
/// the chrome.
#[test]
fn test_cursor_marker_rides_plan_rows_only() -> Result<()> {
    // -- Setup & Fixtures
    let (mut coord, chrome_rows) = pane()?;
    coord.state.scroll.pane_focus = PaneFocus::Transcript;
    coord.state.input.mode = InputMode::Normal;
    coord.state.scroll.following_tail = false;

    // -- Exec & Check: the cursor on the banner's first row paints no marker.
    coord.state.scroll.cursor_visual_row = 0;
    let terminal = render_transcript_pane_to_backend(&mut coord, COLUMNS, ROWS, false, 0);
    assert!(
        !paints_marker(&terminal),
        "a chrome row carries no cursor marker"
    );

    // -- Exec & Check: the cursor on the plan's first row paints it under the
    // chrome, on the row the paint put the plan's first row on.
    coord.state.scroll.cursor_visual_row = chrome_rows;
    let terminal = render_transcript_pane_to_backend(&mut coord, COLUMNS, ROWS, false, 0);
    let plan_first_row = u16::try_from(chrome_rows)?;
    assert_eq!(
        cell_symbol(&terminal, 0, plan_first_row),
        ">",
        "the marker rides the plan's first row"
    );
    Ok(())
}

// region:    --- Test Support

/// Whether the pane paints the cursor marker anywhere in its rows.
fn paints_marker(terminal: &ratatui::Terminal<ratatui::backend::TestBackend>) -> bool {
    (0..ROWS).any(|y| (0..COLUMNS).any(|x| cell_symbol(terminal, x, y) == ">"))
}

// endregion: --- Test Support
