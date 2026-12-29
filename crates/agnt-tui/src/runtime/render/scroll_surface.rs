use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Text},
    widgets::{
        Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState, StatefulWidget, Widget,
    },
};

use crate::rendering::theme::TuiTheme;
use crate::runtime::panels::help_panel_max_scroll;
use crate::state::PANEL_PAGE_LINES;

use super::frame::TABLE_HEADER_ROWS;
use super::picker_table::{PickerTableLayout, paint_picker_table};

// region:    --- Types

/// The external state of a [`ScrollSurface`]: the scroll cursor the caller owns.
///
/// A render clamps the cursor against the surface's content and its viewport and
/// writes the clamped first visible row back into the state — the write-back
/// ratatui's list does — so every reader (the panel's position cue, a hit map, a
/// test) reads the state instead of re-deriving the clamp.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ScrollSurfaceState {
    offset: usize,
}

impl ScrollSurfaceState {
    /// The cursor as the state holds it: the requested offset before the first
    /// render, the clamped first visible row after one.
    pub(crate) fn offset(&self) -> usize {
        self.offset
    }

    pub(crate) fn scroll_up(&mut self) {
        self.offset = self.offset.saturating_sub(1);
    }

    pub(crate) fn scroll_down(&mut self) {
        self.offset = self.offset.saturating_add(1);
    }

    pub(crate) fn scroll_page_up(&mut self) {
        self.offset = self.offset.saturating_sub(PANEL_PAGE_LINES);
    }

    pub(crate) fn scroll_page_down(&mut self) {
        self.offset = self.offset.saturating_add(PANEL_PAGE_LINES);
    }

    /// Jump the cursor to `offset`. The next render clamps it into range.
    pub(crate) fn scroll_to(&mut self, offset: usize) {
        self.offset = offset;
    }
}

/// The window signal of a scrolling table: where the surface gets the rows it
/// paints and where the bar's thumb sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableScroll {
    /// The surface resolves the window from the selection the way ratatui's
    /// table does — the selected row stays in view — and writes the first
    /// painted row back into the state.
    Resolved,
    /// The rows arrive pre-windowed: `base` is the first row's index in the
    /// full content and `content` the full row count the rows were cut from, so
    /// the state's offset is seeded from `base` and the bar's content math uses
    /// `content`.
    Windowed { base: usize, content: usize },
}

/// The scrolling surface a popup panel paints: it owns the viewport, the clamp
/// of the caller's cursor, the clip of the injected rows and the bar on the
/// rect's right edge. The content is injected per frame, so the surface holds
/// nothing between renders — the caller keeps the state, the surface renders.
pub(crate) struct ScrollSurface<'a> {
    content: ScrollSurfaceContent<'a>,
    theme: &'a TuiTheme,
}

/// The content a [`ScrollSurface`] paints: wrapped text rows or a picker table.
enum ScrollSurfaceContent<'a> {
    /// Wrapped panel rows, one painted row each.
    Lines(Vec<Line<'static>>),
    /// A picker table: a styled header row, the data rows below it, and the
    /// column layout the solver resolves.
    Table(ScrollSurfaceTable<'a>),
}

/// A picker table's injected content: the header, the rows, the column layout,
/// the selection, and the window signal the surface derives its bar from.
struct ScrollSurfaceTable<'a> {
    header: Row<'static>,
    rows: Vec<Row<'static>>,
    layout: PickerTableLayout<'a>,
    selected: Option<usize>,
    scroll: TableScroll,
}

impl ScrollSurfaceTable<'_> {
    /// What the table claims and what its band shows: the content row count
    /// and the rows the table paints.
    ///
    /// A resolved table hands over every row and the band's body caps the
    /// window; a windowed table hands over the model's window, so the rows it
    /// holds are what the band shows and the model's full count is the content.
    fn bounds(&self, area: Rect) -> (usize, usize) {
        match self.scroll {
            TableScroll::Resolved => (self.rows.len(), table_band_body_rows(area)),
            TableScroll::Windowed { content, .. } => (content, self.rows.len()),
        }
    }
}

impl<'a> ScrollSurface<'a> {
    /// A surface over wrapped text rows.
    pub(crate) fn lines(lines: Vec<Line<'static>>, theme: &'a TuiTheme) -> Self {
        Self {
            content: ScrollSurfaceContent::Lines(lines),
            theme,
        }
    }

    /// A surface over a picker table. The header arrives unstyled: the surface
    /// owns the header style, the column spacing, the selection symbol, and the
    /// focus row style.
    pub(crate) fn table(
        header: Row<'static>,
        rows: Vec<Row<'static>>,
        layout: PickerTableLayout<'a>,
        selected: Option<usize>,
        scroll: TableScroll,
        theme: &'a TuiTheme,
    ) -> Self {
        Self {
            content: ScrollSurfaceContent::Table(ScrollSurfaceTable {
                header,
                rows,
                layout,
                selected,
                scroll,
            }),
            theme,
        }
    }

    /// Paint the surface's bar on the rect's right edge column: the transcript's
    /// bar, from the content's max scroll and the first visible row.
    fn paint_bar(
        area: Rect,
        buf: &mut Buffer,
        max_scroll: usize,
        position: usize,
        theme: &TuiTheme,
    ) {
        let mut bar = ScrollbarState::new(max_scroll).position(position.min(max_scroll));
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .thumb_symbol("┃")
            .thumb_style(theme.scrollbar_thumb())
            .track_style(theme.scrollbar_track())
            .render(area, buf, &mut bar);
    }
}

/// The width a scrolling table resolves its columns against: `width` columns —
/// the band's width, or the budget width a model derives its cell budgets from —
/// less the bar column when the table's `content_rows` overflow the
/// `visible_rows` it paints. The surface and the arm's column budgets both read
/// this one signal, so no cell text paints into the bar column and a fitting
/// table keeps its full width.
pub(crate) fn table_column_width(width: u16, content_rows: usize, visible_rows: usize) -> u16 {
    if content_rows > visible_rows {
        width.saturating_sub(1)
    } else {
        width
    }
}

/// The rows a table band shows below its header row: the viewport a resolved
/// table's rows are windowed into.
pub(crate) fn table_band_body_rows(band: Rect) -> usize {
    usize::from(band.height.saturating_sub(TABLE_HEADER_ROWS))
}

// region:    --- StatefulWidget

impl StatefulWidget for ScrollSurface<'_> {
    type State = ScrollSurfaceState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let viewport_rows = usize::from(area.height);
        let theme = self.theme;

        match self.content {
            ScrollSurfaceContent::Lines(lines) => {
                let content_rows = lines.len();
                let max_scroll = help_panel_max_scroll(&lines, area.height);
                state.offset = state.offset.min(max_scroll);
                let offset = state.offset;
                Paragraph::new(Text::from(lines))
                    .scroll((u16::try_from(offset).unwrap_or(u16::MAX), 0))
                    .render(area, buf);
                if content_rows > viewport_rows {
                    Self::paint_bar(area, buf, max_scroll, offset, theme);
                }
            }
            ScrollSurfaceContent::Table(table) => {
                let (content_rows, visible_rows) = table.bounds(area);
                // The bar column comes off the table's width, so the solver
                // lays the columns out in the cells the bar leaves free.
                let table_area = Rect {
                    width: table_column_width(area.width, content_rows, visible_rows),
                    ..area
                };
                let painted_from = paint_picker_table(
                    buf,
                    table_area,
                    table.header,
                    table.rows,
                    table.layout,
                    table.selected,
                    theme,
                );
                // The write-back: a resolved table scrolls to keep its selection
                // in view and reports the first row it painted; a windowed table
                // paints the model's window from its first row, so the state
                // carries the model's window start over the full content.
                state.offset = match table.scroll {
                    TableScroll::Resolved => painted_from,
                    TableScroll::Windowed { base, .. } => base,
                };
                if table_area.width < area.width {
                    let max_scroll = content_rows.saturating_sub(visible_rows);
                    Self::paint_bar(area, buf, max_scroll, state.offset, theme);
                }
            }
        }
    }
}

// endregion: --- StatefulWidget
