//! The scroll panels' position cue row: Help, Status, and Skills paint their
//! scroll position on a fixed row inside the popup instead of the border title,
//! so the numbers survive a narrow popup and never clip with the title.

use agnt_render::catalog::panel::SCROLL_CONTROLS_LINE;
use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::Rect,
    text::{Line, Text},
};
use unicode_width::UnicodeWidthStr;

use crate::rendering::theme::TuiTheme;
use crate::runtime::panels::{help_panel_max_scroll, scroll_panel_cue_row, scroll_panel_title};
use crate::runtime::render::ScrollSurfaceState;
use crate::runtime::render::frame::{ModalPanelKind, modal_rect_for_panel};
use crate::runtime::render::render_scroll_text_panel;
use crate::runtime::test_driver::RenderLoopDriver;
use crate::state::InfoPanel;
use crate::view::TuiView;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

const SCREEN_WIDTH: u16 = 36;
const SCREEN_HEIGHT: u16 = 9;
const BODY_ROWS: u16 = 4;

/// The panel's content lines, one per row so the scroll offset is readable.
fn panel_lines(count: usize) -> Vec<Line<'static>> {
    (0..count)
        .map(|idx| Line::from(format!("line {idx}")))
        .collect()
}

/// A popup that leaves a margin on every side of the fixture screen.
fn popup_rect() -> Rect {
    Rect::new(2, 1, 30, 7)
}

/// The rows a terminal painted, one string per screen row.
fn painted_rows(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let buffer = terminal.backend().buffer();
    (buffer.area.top()..buffer.area.bottom())
        .map(|y| {
            (buffer.area.left()..buffer.area.right())
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// One screen row of a plain-text buffer dump.
fn row_of(buffer_text: &str, y: u16) -> Result<String> {
    buffer_text
        .lines()
        .nth(usize::from(y))
        .map(str::to_string)
        .ok_or_else(|| format!("should paint screen row {y}").into())
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a scroll panel's content exceeds its viewport, THEN the popup's first
/// inner row SHALL carry the position `'{start}-{end} / {total}'` with the keys
/// hint, and the title SHALL carry the base label alone.
#[test]
fn test_scroll_panel_position_row_shows_the_position_when_content_overflows() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let popup = popup_rect();
    let inner = crate::runtime::render::frame::popup_content_rect(popup);
    let lines = panel_lines(10);
    let cue = scroll_panel_cue_row(lines.len(), BODY_ROWS, 0, inner.width);
    let mut scroll = ScrollSurfaceState::default();
    let mut terminal = Terminal::new(TestBackend::new(SCREEN_WIDTH, SCREEN_HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        render_scroll_text_panel(frame, popup, "Help", Text::from(lines), &mut scroll, &theme);
    })?;
    let rows = painted_rows(&terminal);

    // -- Check
    assert!(
        cue.contains("1-4 / 10"),
        "the fixture must overflow the viewport with a position: {cue:?}"
    );
    let cue_row = rows
        .get(usize::from(inner.y))
        .ok_or("should paint the popup's first inner row")?;
    assert!(
        cue_row.contains(&cue),
        "the popup's first inner row carries the position cue: {cue_row:?}"
    );
    let title_row = rows
        .get(usize::from(popup.y))
        .ok_or("should paint the popup's title row")?;
    assert!(
        title_row.contains("Help"),
        "the title row carries the base panel label: {title_row:?}"
    );
    assert!(
        !title_row.contains(" / "),
        "the title row carries no position cue: {title_row:?}"
    );
    Ok(())
}

/// WHEN a scroll panel's content fits its viewport, THEN the cue row SHALL show
/// the keys hint and no position numbers.
#[test]
fn test_scroll_panel_position_row_shows_the_keys_when_content_fits() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let popup = popup_rect();
    let inner = crate::runtime::render::frame::popup_content_rect(popup);
    let lines = panel_lines(2);
    let cue = scroll_panel_cue_row(lines.len(), BODY_ROWS, 0, inner.width);
    let mut scroll = ScrollSurfaceState::default();
    let mut terminal = Terminal::new(TestBackend::new(SCREEN_WIDTH, SCREEN_HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        render_scroll_text_panel(
            frame,
            popup,
            "Status",
            Text::from(lines),
            &mut scroll,
            &theme,
        );
    })?;
    let rows = painted_rows(&terminal);

    // -- Check
    assert_eq!(
        cue, SCROLL_CONTROLS_LINE,
        "fitting content shows the keys hint alone"
    );
    let cue_row = rows
        .get(usize::from(inner.y))
        .ok_or("should paint the popup's first inner row")?;
    assert!(
        cue_row.contains(SCROLL_CONTROLS_LINE),
        "the cue row carries the scroll keys: {cue_row:?}"
    );
    assert!(
        !cue_row.contains(" / "),
        "the cue row carries no position numbers while the content fits: {cue_row:?}"
    );
    Ok(())
}

/// WHEN the viewport sits at either end of the range, THEN the cue row SHALL
/// still carry a position — never an empty row.
#[test]
fn test_scroll_panel_position_row_renders_at_both_ends_of_the_range() -> Result<()> {
    // -- Setup & Fixtures
    let lines = panel_lines(10);
    let max_scroll = help_panel_max_scroll(&lines, BODY_ROWS);

    // -- Exec
    let top = scroll_panel_cue_row(lines.len(), BODY_ROWS, 0, 60);
    let bottom = scroll_panel_cue_row(lines.len(), BODY_ROWS, max_scroll, 60);

    // -- Check
    assert!(
        top.starts_with(SCROLL_CONTROLS_LINE) && top.contains("1-4 / 10"),
        "the top of the range reports the first visible row: {top:?}"
    );
    assert!(
        bottom.starts_with(SCROLL_CONTROLS_LINE) && bottom.contains("7-10 / 10"),
        "the end of the range reports the last visible row: {bottom:?}"
    );
    Ok(())
}

/// WHEN the row is narrower than the full cue, THEN the cue row SHALL keep the
/// position numbers whole and drop the keys hint; only a row narrower than the
/// numbers themselves ellipsizes them.
#[test]
fn test_scroll_panel_position_row_keeps_the_numbers_on_a_narrow_row() -> Result<()> {
    // -- Setup & Fixtures
    let lines = panel_lines(10);

    // -- Exec
    let full = scroll_panel_cue_row(lines.len(), BODY_ROWS, 0, 60);
    let position_only = scroll_panel_cue_row(lines.len(), BODY_ROWS, 0, 10);
    let squeezed = scroll_panel_cue_row(lines.len(), BODY_ROWS, 0, 5);

    // -- Check
    assert!(
        full.contains("1-4 / 10"),
        "the wide row carries the keys and the position: {full:?}"
    );
    assert_eq!(
        position_only, "1-4 / 10",
        "a row that holds the numbers alone drops the keys hint"
    );
    assert!(
        UnicodeWidthStr::width(squeezed.as_str()) <= 5 && squeezed.ends_with('…'),
        "a row narrower than the numbers ellipsizes them at the row width: {squeezed:?}"
    );
    Ok(())
}

/// WHEN the title renders, THEN it SHALL contain the base label only and SHALL
/// still ellipsize at the popup width less the two border corners.
#[test]
fn test_scroll_panel_title_is_the_base_label_only() -> Result<()> {
    // -- Setup & Fixtures
    let long_base = "Status ".repeat(12);
    let popup_width = 42u16;

    // -- Exec
    let long_title = scroll_panel_title(&long_base, popup_width);

    // -- Check
    for base in ["Help", "Status", "Skills"] {
        assert_eq!(
            scroll_panel_title(base, popup_width),
            base,
            "the {base} title carries the base label alone"
        );
    }
    assert_eq!(
        UnicodeWidthStr::width(long_title.as_str()),
        usize::from(popup_width - 2),
        "the title still ellipsizes at the title row: {long_title:?}"
    );
    assert!(
        long_title.ends_with('…'),
        "the overflowing title ellipsizes with a marker: {long_title:?}"
    );
    Ok(())
}

/// WHEN the panel scrolls, THEN the body SHALL start at the scroll offset below
/// the fixed cue row, and the cue row SHALL NOT scroll with it.
#[test]
fn test_scroll_panel_body_scrolls_below_the_fixed_cue_row() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let popup = popup_rect();
    let inner = crate::runtime::render::frame::popup_content_rect(popup);
    let lines = panel_lines(10);
    let cue = "5-8 / 10";
    let mut scroll = ScrollSurfaceState::default();
    scroll.scroll_to(4);
    let mut terminal = Terminal::new(TestBackend::new(SCREEN_WIDTH, SCREEN_HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        render_scroll_text_panel(frame, popup, "Help", Text::from(lines), &mut scroll, &theme);
    })?;
    let rows = painted_rows(&terminal);

    // -- Check
    let cue_row = rows
        .get(usize::from(inner.y))
        .ok_or("should paint the popup's first inner row")?;
    assert!(
        cue_row.contains(cue),
        "the cue row stays fixed at the top of the body: {cue_row:?}"
    );
    let first_body_row = rows
        .get(usize::from(inner.y) + 1)
        .ok_or("should paint the body's first row")?;
    assert!(
        first_body_row.contains("line 4"),
        "the body starts at the scroll offset: {first_body_row:?}"
    );
    let second_body_row = rows
        .get(usize::from(inner.y) + 2)
        .ok_or("should paint the body's second row")?;
    assert!(
        second_body_row.contains("line 5"),
        "the body's second row follows the offset: {second_body_row:?}"
    );
    Ok(())
}

/// WHEN the Help panel draws through the real render loop, THEN its popup SHALL
/// carry the position cue on the first inner row and the bare label in the
/// title.
#[tokio::test]
async fn test_scroll_panel_position_row_renders_inside_the_help_popup() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(68, 24);
    driver
        .coordinator_mut()
        .state
        .open_info_panel(InfoPanel::Help);

    // -- Exec
    driver.advance_with_frame(&[]).await?;
    let buffer_text = driver.buffer_text();

    // -- Check
    let popup = modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        ModalPanelKind::Help,
        None,
    );
    let inner = crate::runtime::render::frame::popup_content_rect(popup);
    let (_, lines) = TuiTheme::default().help_panel_lines(inner.width);
    let body_height = inner.height.saturating_sub(1);
    let cue = scroll_panel_cue_row(lines.len(), body_height, 0, inner.width);
    assert!(
        cue.contains(" / "),
        "the fixture must overflow the help viewport: {cue:?}"
    );
    let cue_row = row_of(&buffer_text, inner.y)?;
    assert!(
        cue_row.contains(&cue),
        "the help popup's first inner row carries the position cue: {cue_row:?}"
    );
    let title_row = row_of(&buffer_text, popup.y)?;
    assert!(
        title_row.contains("Help") && !title_row.contains(" / "),
        "the help title carries the base label only: {title_row:?}"
    );
    Ok(())
}

/// WHEN the terminal is narrow enough that the title would have clipped the
/// cue, THEN the position numbers SHALL still paint on the popup's cue row.
#[tokio::test]
async fn test_scroll_panel_position_row_survives_a_narrow_popup() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(36, 14);
    driver
        .coordinator_mut()
        .state
        .open_info_panel(InfoPanel::Help);

    // -- Exec
    driver.advance_with_frame(&[]).await?;
    let buffer_text = driver.buffer_text();

    // -- Check
    let popup = modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        ModalPanelKind::Help,
        None,
    );
    let inner = crate::runtime::render::frame::popup_content_rect(popup);
    let cue_row = row_of(&buffer_text, inner.y)?;
    assert!(
        cue_row.contains(" / "),
        "the narrow popup's cue row still carries the position numbers: {cue_row:?}"
    );
    Ok(())
}

// endregion: --- Tests
