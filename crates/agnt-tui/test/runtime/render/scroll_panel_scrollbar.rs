//! The scroll panels' vertical scrollbar: drawn on the body's right edge while
//! the content runs past the viewport, the thumb spanning the viewport's share
//! of the content and riding from the top of the track at scroll zero to its
//! bottom at the last scroll position.

use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::Rect,
    text::{Line, Text},
};

use crate::rendering::theme::TuiTheme;
use crate::runtime::panels::help_panel_max_scroll;
use crate::runtime::render::ScrollSurfaceState;
use crate::runtime::render::frame::{ModalPanelKind, modal_rect_for_panel};
use crate::runtime::render::render_scroll_text_panel;
use crate::runtime::test_driver::RenderLoopDriver;
use crate::state::InfoPanel;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

const SCREEN_WIDTH: u16 = 36;
const SCREEN_HEIGHT: u16 = 9;
const BODY_ROWS: u16 = 4;
const THUMB: &str = "┃";
const TRACK: &str = "║";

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

/// The rect the panel's body paints inside `popup`: the popup's content rect
/// (border and content inset), less the first content row, which is the
/// position cue.
fn body_rect(popup: Rect) -> Rect {
    let inner = crate::runtime::render::frame::popup_content_rect(popup);
    Rect {
        y: inner.y.saturating_add(1),
        height: inner.height.saturating_sub(1),
        ..inner
    }
}

/// Paints one scroll panel body and returns the scrollbar column's glyphs, one
/// per body row.
fn bar_column(content_rows: usize, scroll: usize, theme: &TuiTheme) -> Result<Vec<String>> {
    let popup = popup_rect();
    let body = body_rect(popup);
    let lines = panel_lines(content_rows);
    let mut scroll_state = ScrollSurfaceState::default();
    scroll_state.scroll_to(scroll);
    let mut terminal = Terminal::new(TestBackend::new(SCREEN_WIDTH, SCREEN_HEIGHT))?;
    terminal.draw(|frame| {
        render_scroll_text_panel(
            frame,
            popup,
            "Help",
            Text::from(lines),
            &mut scroll_state,
            theme,
        );
    })?;
    let buffer = terminal.backend().buffer();
    Ok((body.top()..body.bottom())
        .map(|y| {
            buffer[(body.right().saturating_sub(1), y)]
                .symbol()
                .to_string()
        })
        .collect())
}

/// The body rows whose scrollbar cell carries the thumb glyph.
fn thumb_rows(column: &[String]) -> Vec<usize> {
    column
        .iter()
        .enumerate()
        .filter(|(_, glyph)| glyph.as_str() == THUMB)
        .map(|(row, _)| row)
        .collect()
}

/// The scrollbar column of the open Help panel in the driver's last frame.
fn help_bar_column(driver: &RenderLoopDriver) -> Result<Vec<String>> {
    let popup = modal_rect_for_panel(
        driver.state().scroll.transcript_area,
        ModalPanelKind::Help,
        None,
    );
    let body = body_rect(popup);
    let x = body.right().saturating_sub(1);
    Ok((body.top()..body.bottom())
        .map(|y| driver.cell_at(x, y).symbol)
        .collect())
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the panel sits at scroll zero, THEN the scrollbar thumb SHALL sit at the
/// top of its track.
#[test]
fn test_scroll_panel_scrollbar_thumb_starts_at_the_top() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();

    // -- Exec
    let column = bar_column(10, 0, &theme)?;

    // -- Check
    let thumbs = thumb_rows(&column);
    assert_eq!(
        thumbs.first(),
        Some(&0),
        "the thumb starts on the track's first row: {column:?}"
    );
    assert!(
        column.iter().any(|glyph| glyph == TRACK),
        "the rows below the thumb carry the track: {column:?}"
    );
    Ok(())
}

/// WHEN the panel sits at its last scroll position, THEN the scrollbar thumb
/// SHALL end on the track's last row.
#[test]
fn test_scroll_panel_scrollbar_thumb_ends_at_the_bottom() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let lines = panel_lines(10);
    let max_scroll = help_panel_max_scroll(&lines, BODY_ROWS);

    // -- Exec
    let column = bar_column(10, max_scroll, &theme)?;

    // -- Check
    let thumbs = thumb_rows(&column);
    assert_eq!(
        thumbs.last(),
        Some(&(column.len() - 1)),
        "the thumb ends on the track's last row at scroll {max_scroll}: {column:?}"
    );
    assert_eq!(
        thumbs.first(),
        Some(&column.len().saturating_sub(thumbs.len())),
        "the thumb fills the track's tail: {column:?}"
    );
    Ok(())
}

/// WHEN the panel scrolls, THEN the thumb SHALL move down the track with the
/// scroll offset.
#[test]
fn test_scroll_panel_scrollbar_thumb_moves_with_the_scroll_offset() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let lines = panel_lines(10);
    let max_scroll = help_panel_max_scroll(&lines, BODY_ROWS);

    // -- Exec
    let top = bar_column(10, 0, &theme)?;
    let middle = bar_column(10, max_scroll / 2, &theme)?;
    let bottom = bar_column(10, max_scroll, &theme)?;

    // -- Check
    let first_row = |column: &[String]| thumb_rows(column).first().copied();
    let (top_row, middle_row, bottom_row) = (
        first_row(&top).ok_or("should draw a thumb at scroll zero")?,
        first_row(&middle).ok_or("should draw a thumb at mid scroll")?,
        first_row(&bottom).ok_or("should draw a thumb at the last scroll")?,
    );
    assert!(
        top_row < middle_row && middle_row < bottom_row,
        "the thumb rides down the track: top {top_row}, middle {middle_row}, bottom {bottom_row}"
    );
    Ok(())
}

/// WHEN the panel's content fits its viewport, THEN no scrollbar SHALL draw.
#[test]
fn test_scroll_panel_scrollbar_is_hidden_when_content_fits() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();

    // -- Exec
    let column = bar_column(3, 0, &theme)?;

    // -- Check
    assert!(
        !column.iter().any(|glyph| glyph == THUMB || glyph == TRACK),
        "a fitting panel draws neither thumb nor track: {column:?}"
    );
    Ok(())
}

/// WHEN the scrollbar draws, THEN its thumb and track SHALL wear the theme's
/// scrollbar ink.
#[test]
fn test_scroll_panel_scrollbar_wears_the_theme_ink() -> Result<()> {
    // -- Setup & Fixtures
    let theme = TuiTheme::default();
    let popup = popup_rect();
    let body = body_rect(popup);
    let lines = panel_lines(10);
    let mut scroll = ScrollSurfaceState::default();
    let mut terminal = Terminal::new(TestBackend::new(SCREEN_WIDTH, SCREEN_HEIGHT))?;

    // -- Exec
    terminal.draw(|frame| {
        render_scroll_text_panel(frame, popup, "Help", Text::from(lines), &mut scroll, &theme);
    })?;
    let buffer = terminal.backend().buffer();
    let column_x = body.right().saturating_sub(1);
    let thumb_style = buffer[(column_x, body.top())].style();
    let track_style = buffer[(column_x, body.bottom().saturating_sub(1))].style();

    // -- Check
    assert_eq!(
        theme.scrollbar_thumb().fg,
        theme.focus.fg,
        "the theme's thumb style is its focus slot"
    );
    assert_eq!(
        theme.scrollbar_track().fg,
        theme.subtle_meta.fg,
        "the theme's track style is its unfocused chrome slot"
    );
    assert_eq!(
        thumb_style.fg,
        theme.scrollbar_thumb().fg,
        "the thumb cell wears the theme's thumb ink: {thumb_style:?}"
    );
    assert_eq!(
        track_style.fg,
        theme.scrollbar_track().fg,
        "the track cell wears the theme's track ink: {track_style:?}"
    );
    Ok(())
}

/// WHEN the Help panel draws through the real render loop, THEN its scrollbar
/// SHALL ride the body's right edge from the track's top at scroll zero to its
/// bottom at the last scroll position.
#[tokio::test]
async fn test_scroll_panel_scrollbar_renders_inside_the_help_popup() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(68, 12);
    driver
        .coordinator_mut()
        .state
        .open_info_panel(InfoPanel::Help);

    // -- Exec: the opening frame, then a frame at the last scroll position.
    driver.advance_with_frame(&[]).await?;
    let top_column = help_bar_column(&driver)?;
    driver
        .coordinator_mut()
        .state
        .info_panel_scroll
        .scroll_to(usize::MAX);
    driver.coordinator_mut().mark_render_needed();
    driver.advance_with_frame(&[]).await?;
    let bottom_column = help_bar_column(&driver)?;

    // -- Check
    assert_eq!(
        thumb_rows(&top_column).first(),
        Some(&0),
        "the help panel's thumb starts on the track's first row: {top_column:?}"
    );
    assert_eq!(
        thumb_rows(&bottom_column).last(),
        Some(&(bottom_column.len() - 1)),
        "the help panel's thumb reaches the track's last row: {bottom_column:?}"
    );
    Ok(())
}

// endregion: --- Tests
