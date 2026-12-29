//! The scroll surface's table variant: a picker table painted through the
//! surface — the window signal per family, the write-back the click map reads,
//! the bar on the band's last column, and the column reservation that keeps
//! cell text out of that column.

use ratatui::{
    Terminal,
    backend::TestBackend,
    layout::{Constraint, Rect},
    widgets::{Cell, Row},
};

use crate::rendering::theme::TuiTheme;
use crate::runtime::render::picker_table::PickerTableLayout;
use crate::runtime::render::{
    ScrollSurface, ScrollSurfaceState, TableScroll, table_band_body_rows, table_column_width,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The table's columns: a fixed label column and a column that claims whatever
/// the band leaves, so long cell text reaches the band's last column.
const COLUMNS: [Constraint; 2] = [Constraint::Length(8), Constraint::Min(0)];

/// The cell shape of the bar column: its glyph and its foreground ink.
type CellInk = (String, Option<ratatui::style::Color>);

/// The band the tests paint: a header row over a five-row body.
fn band() -> Rect {
    Rect::new(0, 0, 30, 6)
}

/// The table header the surface styles itself.
fn header() -> Row<'static> {
    Row::new(vec!["LABEL", "VALUE"])
}

/// `count` body rows labelled with their index, and a value wide enough to
/// reach the band's last column in the full band width.
fn rows(count: usize) -> Vec<Row<'static>> {
    (0..count)
        .map(|idx| {
            Row::new(vec![
                Cell::from(format!("row{idx}")),
                Cell::from("0123456789abcdefghij"),
            ])
        })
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
fn column_span(terminal: &Terminal<TestBackend>, x: u16, top: u16, height: u16) -> Vec<CellInk> {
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

/// Renders `rows` through the surface's table path in `area` of a
/// `width` × `height` terminal, returning the terminal and the state the
/// render wrote back.
fn paint(
    rows: Vec<Row<'static>>,
    selected: Option<usize>,
    scroll: TableScroll,
    width: u16,
    height: u16,
    area: Rect,
    state: &mut ScrollSurfaceState,
) -> Result<Terminal<TestBackend>> {
    let theme = TuiTheme::default();
    let columns: &'static [Constraint] = &COLUMNS;
    let mut terminal = Terminal::new(TestBackend::new(width, height))?;
    terminal.draw(|frame| {
        frame.render_stateful_widget(
            ScrollSurface::table(
                header(),
                rows,
                PickerTableLayout {
                    columns,
                    spacing: 1,
                },
                selected,
                scroll,
                &theme,
            ),
            area,
            state,
        );
    })?;
    Ok(terminal)
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a resolved table's selection sits past the band, THEN the surface SHALL
/// scroll the table to keep the selection in view and write the first row it
/// painted back into the state the click map reads.
#[test]
fn test_scroll_surface_table_resolved_writes_the_first_painted_row_back() -> Result<()> {
    // -- Setup & Fixtures: 20 rows in a five-row body, selected row 8.
    let mut state = ScrollSurfaceState::default();

    // -- Exec
    let terminal = paint(
        rows(20),
        Some(8),
        TableScroll::Resolved,
        30,
        6,
        band(),
        &mut state,
    )?;

    // -- Check: the write-back names row 4, and the band paints rows 4 through
    // 8 below its header.
    assert_eq!(
        state.offset(),
        4,
        "the write-back is the first row the table painted"
    );
    let painted: Vec<String> = (0..6).map(|y| row_text(&terminal, y)).collect();
    assert!(
        painted[0].contains("LABEL"),
        "the band's first row is the table header: {painted:?}"
    );
    assert!(
        painted[1].contains("row4"),
        "the body starts at the resolved row 4: {painted:?}"
    );
    assert!(
        painted[5].contains("row8"),
        "the selected row stays in view: {painted:?}"
    );
    Ok(())
}

/// WHILE a windowed table renders, THE surface SHALL seed the state's offset
/// from the model's window start and paint the injected rows from the first
/// one, because the model already cut the window.
#[test]
fn test_scroll_surface_table_windowed_seeds_the_state_from_the_base() -> Result<()> {
    // -- Setup & Fixtures: rows 4 through 8 of 20, the window's own row 2
    // selected.
    let mut state = ScrollSurfaceState::default();
    let window: Vec<Row<'static>> = (4..9)
        .map(|idx| {
            Row::new(vec![
                Cell::from(format!("row{idx}")),
                Cell::from("0123456789abcdefghij"),
            ])
        })
        .collect();

    // -- Exec
    let terminal = paint(
        window,
        Some(2),
        TableScroll::Windowed {
            base: 4,
            content: 20,
        },
        30,
        6,
        band(),
        &mut state,
    )?;

    // -- Check: the state carries the window's base over the full content and
    // the band paints the injected rows unchanged.
    assert_eq!(
        state.offset(),
        4,
        "a windowed table seeds its offset from the window's base"
    );
    let painted: Vec<String> = (0..6).map(|y| row_text(&terminal, y)).collect();
    assert!(
        painted[1].contains("row4"),
        "the injected window paints from its first row: {painted:?}"
    );
    assert!(
        painted[3].starts_with('❯') && painted[3].contains("row6"),
        "the selection symbol marks the window's selected row: {painted:?}"
    );
    Ok(())
}

/// WHEN a table's rows overflow its band, THEN the surface SHALL paint the bar
/// on the band's last column, and a windowed bar SHALL be the same bar a
/// resolved table paints for the same window.
#[test]
fn test_scroll_surface_table_paints_the_bar_on_the_bands_last_column() -> Result<()> {
    // -- Setup & Fixtures: the resolved table's window (rows 4 through 8 of 20)
    // and the same window handed over pre-windowed.
    let theme = TuiTheme::default();
    let mut resolved_state = ScrollSurfaceState::default();
    let mut windowed_state = ScrollSurfaceState::default();
    let mut top_state = ScrollSurfaceState::default();

    // -- Exec
    let resolved = paint(
        rows(20),
        Some(8),
        TableScroll::Resolved,
        30,
        6,
        band(),
        &mut resolved_state,
    )?;
    let windowed = paint(
        rows(5),
        Some(4),
        TableScroll::Windowed {
            base: 4,
            content: 20,
        },
        30,
        6,
        band(),
        &mut windowed_state,
    )?;
    let top = paint(
        rows(5),
        Some(0),
        TableScroll::Windowed {
            base: 0,
            content: 20,
        },
        30,
        6,
        band(),
        &mut top_state,
    )?;

    // -- Check: the last column carries the bar's glyphs and inks only.
    let bar = column_span(&resolved, 29, 0, 6);
    assert!(
        bar.iter().all(|(glyph, _)| glyph == "┃" || glyph == "║"),
        "the band's last column is the bar: {bar:?}"
    );
    assert!(
        bar.iter()
            .any(|(glyph, ink)| glyph == "┃" && *ink == theme.focus.fg),
        "the thumb rides in the focus ink: {bar:?}"
    );
    assert!(
        bar.iter()
            .any(|(glyph, ink)| glyph == "║" && *ink == theme.subtle_meta.fg),
        "the rail rides in the subtle meta ink: {bar:?}"
    );

    // -- Check: the windowed bar is the resolved bar for the same window, and it
    // moves down the rail when the window's base grows.
    assert_eq!(
        column_span(&windowed, 29, 0, 6),
        bar,
        "a windowed bar tracks its base over the full content"
    );
    assert_ne!(
        column_span(&top, 29, 0, 6),
        bar,
        "the thumb tracks the window's base"
    );
    Ok(())
}

/// WHEN a table's rows fit its band, THEN the surface SHALL paint no bar and
/// SHALL keep the full band width for the table's columns.
#[test]
fn test_scroll_surface_table_reserves_no_column_when_the_rows_fit() -> Result<()> {
    // -- Setup & Fixtures: five rows in a five-row body.
    let mut state = ScrollSurfaceState::default();

    // -- Exec
    let terminal = paint(
        rows(5),
        Some(2),
        TableScroll::Resolved,
        30,
        6,
        band(),
        &mut state,
    )?;

    // -- Check: no bar glyph anywhere, and the value column's text reaches the
    // band's last column — the column a bar would have claimed.
    let painted: String = (0..6).map(|y| row_text(&terminal, y)).collect();
    assert!(
        !painted.contains('┃') && !painted.contains('║'),
        "fitting rows paint no bar: {painted:?}"
    );
    let last = terminal.backend().buffer()[(29, 1)].symbol().to_string();
    assert!(
        "0123456789abcdefghij".contains(&last),
        "the table keeps the band's last column when it fits: {last:?}"
    );
    Ok(())
}

/// THE `table_column_width` function SHALL return the width the table resolves
/// its columns against, less one column for the bar exactly when the content
/// overflows the rows the table paints, and THE `table_band_body_rows` function
/// SHALL name those rows for a resolved table: the band less its header row.
#[test]
fn test_scroll_surface_table_column_width_shrinks_only_on_overflow() -> Result<()> {
    // -- Setup & Fixtures: a band whose body shows five rows.
    let band = band();
    let visible = table_band_body_rows(band);

    // -- Exec & Check
    assert_eq!(visible, 5, "the band's header row is not a body row");
    assert_eq!(
        table_column_width(30, 5, visible),
        30,
        "a fitting table keeps the full band width"
    );
    assert_eq!(
        table_column_width(30, 6, visible),
        29,
        "an overflowing table gives up one column for the bar"
    );
    assert_eq!(
        table_column_width(30, 200, visible),
        29,
        "the bar claims one column however long the content is"
    );
    Ok(())
}

/// WHILE a windowed table's model hands over fewer rows than its band could
/// show, THE surface SHALL treat the injected rows as the viewport, so the rows
/// the model left out still claim the bar column.
#[test]
fn test_scroll_surface_table_windowed_spare_row_still_paints_the_bar() -> Result<()> {
    // -- Setup & Fixtures: the MCP, Plugins, and Tools models keep one row of
    // the band's body spare, so five content rows arrive as four injected rows
    // in a five-row body.
    let mut state = ScrollSurfaceState::default();

    // -- Exec
    let terminal = paint(
        rows(4),
        Some(0),
        TableScroll::Windowed {
            base: 0,
            content: 5,
        },
        30,
        6,
        band(),
        &mut state,
    )?;

    // -- Check: the reserved row claims the bar column.
    let bar = column_span(&terminal, 29, 0, 6);
    assert!(
        bar.iter().all(|(glyph, _)| glyph == "┃" || glyph == "║"),
        "the band's last column is the bar: {bar:?}"
    );
    Ok(())
}

// endregion: --- Tests
