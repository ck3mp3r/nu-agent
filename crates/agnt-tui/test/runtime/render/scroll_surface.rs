//! The shared scroll surface: the stateful widget the popup panels paint — it
//! owns the clamp of the caller's cursor, the clip of the injected rows and the
//! bar, and writes the clamped cursor back for the position cue and every other
//! reader.

use ratatui::{Terminal, backend::TestBackend, layout::Rect, text::Line};

use crate::rendering::theme::TuiTheme;
use crate::runtime::render::{ScrollSurface, ScrollSurfaceState};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The bar column's cell shape: its glyph and its foreground ink.
type Cell = (String, Option<ratatui::style::Color>);

/// Panel rows one per content row, so the painted window is readable.
fn panel_lines(count: usize) -> Vec<Line<'static>> {
    (0..count)
        .map(|idx| Line::from(format!("line {idx}")))
        .collect()
}

/// One row of the painted buffer.
fn row_text(terminal: &Terminal<TestBackend>, y: u16) -> String {
    let buffer = terminal.backend().buffer();
    (buffer.area.left()..buffer.area.right())
        .map(|x| buffer[(x, y)].symbol().to_string())
        .collect()
}

/// The cells of column `x` from `top` down through `height` rows.
fn column_span(terminal: &Terminal<TestBackend>, x: u16, top: u16, height: u16) -> Vec<Cell> {
    let buffer = terminal.backend().buffer();
    (top..top.saturating_add(height))
        .map(|y| {
            (
                buffer[(x, y)].symbol().to_string(),
                buffer[(x, y)].style().fg,
            )
        })
        .collect()
}

/// Renders the surface over `count` rows into a `width` × `height` terminal at
/// `area`, returning the terminal and the state the render wrote back.
fn render(
    count: usize,
    width: u16,
    height: u16,
    area: Rect,
    state: &mut ScrollSurfaceState,
) -> Result<Terminal<TestBackend>> {
    let theme = TuiTheme::default();
    let lines = panel_lines(count);
    let mut terminal = Terminal::new(TestBackend::new(width, height))?;
    terminal.draw(|frame| {
        frame.render_stateful_widget(ScrollSurface::lines(lines, &theme), area, state);
    })?;
    Ok(terminal)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the caller's cursor sits past either end, THEN the surface SHALL clamp
/// it on render and write the clamped first visible row back into the state.
#[test]
fn test_scroll_surface_clamps_and_writes_the_offset_back() -> Result<()> {
    // -- Setup & Fixtures: 10 content rows in a 4-row viewport, so max is 6.
    let area = Rect::new(0, 0, 20, 4);
    let mut state = ScrollSurfaceState::default();

    // -- Exec & Check: the first render keeps a zero cursor.
    render(10, 20, 4, area, &mut state)?;
    assert_eq!(state.offset(), 0, "a zero cursor stays at the top");

    // -- Exec & Check: a cursor past the end clamps to max and writes back.
    state.scroll_to(usize::MAX);
    render(10, 20, 4, area, &mut state)?;
    assert_eq!(
        state.offset(),
        6,
        "the render clamps the cursor to content less the viewport"
    );
    state.scroll_to(99);
    render(10, 20, 4, area, &mut state)?;
    assert_eq!(state.offset(), 6, "an out-of-range jump clamps too");

    // -- Exec & Check: the state's own steps saturate at both ends.
    state.scroll_down();
    render(10, 20, 4, area, &mut state)?;
    assert_eq!(state.offset(), 6, "scrolling down past the end holds");
    state.scroll_to(0);
    state.scroll_up();
    assert_eq!(state.offset(), 0, "scrolling up at the top holds");
    state.scroll_page_down();
    render(10, 20, 4, area, &mut state)?;
    assert_eq!(state.offset(), 6, "a page down clamps to max");
    Ok(())
}

/// WHEN the content overflows, THEN the surface SHALL paint the rows the clamped
/// cursor names and clip the rest to the area.
#[test]
fn test_scroll_surface_paints_the_rows_from_the_clamped_cursor() -> Result<()> {
    // -- Setup & Fixtures: a 4-row area inside a taller screen, so the rows
    // below the area prove the clip.
    let area = Rect::new(0, 1, 20, 4);
    let mut state = ScrollSurfaceState::default();
    state.scroll_to(4);

    // -- Exec
    let terminal = render(10, 20, 8, area, &mut state)?;

    // -- Check: the four area rows carry lines 4..7 and the screen's other rows
    // stay blank.
    let painted: Vec<String> = (0..8).map(|y| row_text(&terminal, y)).collect();
    assert!(
        painted[0].trim().is_empty(),
        "the row above the area stays blank: {painted:?}"
    );
    for (offset, y) in (1..5).enumerate() {
        assert!(
            painted[y].contains(&format!("line {}", offset + 4)),
            "row {y} carries line {}: {painted:?}",
            offset + 4
        );
    }
    for y in 5..8 {
        assert!(
            painted[y].trim().is_empty(),
            "the row below the area stays blank: {painted:?}"
        );
    }
    Ok(())
}

/// WHEN the content overflows, THEN the surface SHALL paint the transcript bar on
/// the area's right edge column: the same glyphs and inks the transcript golden
/// pins for the same content, viewport and position.
#[test]
fn test_scroll_surface_paints_the_transcript_bar() -> Result<()> {
    // -- Setup & Fixtures: the transcript golden's numbers.
    let theme = TuiTheme::default();
    let area = Rect::new(0, 0, 40, 20);
    let mut state = ScrollSurfaceState::default();
    state.scroll_to(20);

    // -- Exec
    let terminal = render(61, 40, 20, area, &mut state)?;

    // -- Check: the bar column reads as the transcript golden picture.
    let picture = "rrrrrrrTTTTTTTrrrrrr";
    let expected: Vec<Cell> = picture
        .chars()
        .map(|kind| match kind {
            'T' => ("┃".to_string(), theme.focus.fg),
            _ => ("║".to_string(), theme.subtle_meta.fg),
        })
        .collect();
    assert_eq!(
        column_span(&terminal, 39, 0, 20),
        expected,
        "the surface's bar is the transcript's bar"
    );
    Ok(())
}

/// WHEN the content fits the viewport, THEN the surface SHALL paint no bar and
/// reserve no column for one.
#[test]
fn test_scroll_surface_paints_no_bar_when_content_fits() -> Result<()> {
    // -- Setup & Fixtures
    let area = Rect::new(0, 0, 20, 4);

    // -- Exec & Check: content equal to the viewport, and content shorter.
    for count in [4usize, 2] {
        let mut state = ScrollSurfaceState::default();
        state.scroll_to(3);
        let terminal = render(count, 20, 4, area, &mut state)?;
        let painted: String = (0..4).map(|y| row_text(&terminal, y)).collect();
        assert!(
            !painted.contains('┃') && !painted.contains('║'),
            "fitting content paints no bar (count {count}): {painted:?}"
        );
        assert_eq!(
            state.offset(),
            0,
            "a fitting surface clamps the cursor to zero (count {count})"
        );
    }
    Ok(())
}

// endregion: --- Tests
