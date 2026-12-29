//! The TUI drawer: how this surface turns a datum into panel and status rows.
//!
//! One trait carries every row the panels and the status line draw, implemented
//! for the data types they draw from. A datum answers the methods it draws — its
//! details stack, its list row, the entry it stacks as, its message line, its
//! picker row — and answers the neutral value for the rest. The receiver is a
//! concrete type at every call site, so the dispatch stays static, and no free
//! function reads another type's fields to build one of this surface's rows.
//!
//! A row composed from several component states is drawn by the owner that holds
//! them all, as an inherent method on that owner; [`TuiView`] carries the rows a
//! single datum derives. Both are owner calls.
//!
//! The trait carries what a datum answers about its own drawing: the rows it
//! lands as, the style its lane and its status wear, the rows its content
//! occupies at a width, and the paint entries the pane and the picker table
//! derive from it.
//!
//! This is the drawer *beneath* the widget seam, not a second seam: `PaneWidget`
//! owns measure/paint into a `ratatui::Buffer`, and [`TuiView`] owns the rows a
//! panel composes before any buffer exists.

use agnt_kernel::ActiveModel;
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::{Color, Theme};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;

use crate::rendering::theme::TuiTheme;
use crate::runtime::render::RowCache;
use crate::runtime::render::UnhandledPayload;
use crate::runtime::render::clock_cells::ClockCell;
use crate::runtime::render::transcript::PaintWindow;
use crate::state::StatusState;

// region:    --- Types

/// The rows this surface draws, as methods on the data types it draws them from.
///
/// Every implementer is a datum the panels or the status line read: this crate's
/// own state types, and the render layer's `ContentLine` and `TranscriptEntry`
/// when the row keeps the shared vocabulary and the surface composes the rest.
pub(crate) trait TuiView {
    /// The details stack this datum lands as, head first: the identity row and
    /// then what the datum declares. A datum with no details answers nothing.
    fn details_lines(&self) -> Vec<Line<'static>> {
        Vec::new()
    }

    /// One panel list row for this datum, drawn in `theme`. A datum that is
    /// not listed answers `None`, and the panel draws no row for it.
    fn list_row(&self, _theme: &TuiTheme) -> Option<Line<'static>> {
        None
    }

    /// The transcript entry this datum stacks as. A datum that stacks no entry
    /// answers `None`.
    fn transcript_entry(&self) -> Option<TranscriptEntry> {
        None
    }

    /// The status message line this datum draws at `available_width`, or `None`
    /// when it carries no message.
    fn message_line(&self, _theme: &TuiTheme, _available_width: usize) -> Option<Line<'static>> {
        None
    }

    /// The inline-slash row this picker row draws. A datum that is not a picker
    /// row answers an empty line.
    fn picker_row(&self, _ctx: PickerRowCtx<'_>) -> Line<'static> {
        Line::default()
    }

    /// The word this surface prints for the datum's disposition.
    fn disposition(&self) -> &'static str {
        ""
    }

    /// The declared items of this datum as one cell: their names in declaration
    /// order, or the dash that says the datum declares none.
    fn declared_summary(&self) -> String {
        String::new()
    }

    /// The money this datum carries for the status footer, or `None` when it
    /// carries none to show. A datum that is not a cost answers `None`.
    fn cost_total(&self) -> Option<agnt_render::footer::CostTotal> {
        None
    }

    /// The PRICE cell's text this datum draws in a picker, or the empty cell
    /// when it carries no money. A datum that is not a price answers nothing.
    fn price_cell(&self) -> String {
        String::new()
    }

    /// This datum's content painted as one ratatui row.
    fn ratatui_line(&self, _theme: &TuiTheme) -> Line<'static> {
        Line::default()
    }

    /// The style of this datum's lane marker glyph, over `base` — the row ink the
    /// roles that inherit their lane take. A datum that paints no lane answers the
    /// neutral style.
    fn marker_style(&self, _theme: &Theme, _base: Color) -> Style {
        Style::default()
    }

    /// The style of this datum's status indicator.
    fn status_style(&self, _theme: &Theme) -> Style {
        Style::default()
    }

    /// The frame area this datum's row rect covers, or `None` when the rect
    /// paints nothing.
    fn frame_area(&self) -> Option<Rect> {
        None
    }

    /// Paint this datum's transcript window into `buf`, returning the cells
    /// whose glyph reads the frame clock.
    fn paint_transcript_rows(
        &self,
        _window: &PaintWindow<'_>,
        _cache: &mut RowCache,
        _buf: &mut Buffer,
    ) -> Vec<ClockCell> {
        Vec::new()
    }

    /// The cell this datum's animated indicator occupies, or `None` when it
    /// paints no clock-reading indicator.
    fn animated_indicator_cell(
        &self,
        _entry: &TranscriptEntry,
        _window: &PaintWindow<'_>,
        _theme: &Theme,
    ) -> Option<ClockCell> {
        None
    }

    /// The section head rows this picker row list opens.
    fn section_head_count(&self) -> usize {
        0
    }

    /// The index of the row that confirms `active`, or the first row when none
    /// does.
    fn level_selection(&self, _active: &ActiveModel) -> usize {
        0
    }

    /// The help panel's title and rows at `width`.
    fn help_panel_lines(&self, _width: u16) -> (&'static str, Vec<Line<'static>>) {
        ("", Vec::new())
    }
}

/// The drawer's state for one inline-slash pass: which row is selected, the
/// style vocabulary, the width the row's text may take, the live availability
/// facts the row's style derives from, and the pass's warn-once accounting.
#[derive(Clone, Copy)]
pub(crate) struct PickerRowCtx<'a> {
    pub selected: bool,
    pub theme: &'a TuiTheme,
    pub text_budget: usize,
    pub status: &'a StatusState,
    pub unhandled: &'a UnhandledPayload,
}

// endregion: --- Types
