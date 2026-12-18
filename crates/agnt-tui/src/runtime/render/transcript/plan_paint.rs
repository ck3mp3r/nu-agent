//! The pane's encoder for one frame plan: the blocks the plan carries, and the
//! entries the rendered-row cache answers.
//!
//! The plan is the frame's geometry and nothing else decides a row: this encoder
//! walks its blocks and asks the surface for the bytes. A block that carries its
//! own rows is a spacer the manager's rules placed, and it is encoded here; a block
//! that carries none is an entry the measure memo answered, and the entry is copied
//! out of the row cache — or rendered once and parked — at the rect the plan gave
//! it.

use ratatui::buffer::Buffer;

use agnt_render::transcript::render::RowIR;
use agnt_render::{PlannedItem, Theme, TranscriptBackend};

use crate::runtime::render::clock_cells::ClockCell;
use crate::runtime::render::row_cache::RowCache;
use crate::runtime::render::transcript::PaintWindow;
use crate::runtime::render::transcript::entry_paint::{EntryPaint, paint_entry_rows};
use crate::state::TranscriptStore;
use crate::view::TuiView;
use crate::widgets::{PaintCtx, encode_row};

// region:    --- Types

/// The pane's encoder over the store's frame plan: the window it paints, the
/// buffer it paints into, and the cache that answers an unchanged entry.
///
/// The clock cells it collects are the paint's own report: the cells whose glyph
/// reads the frame clock are what a clock-only frame repaints, so they leave the
/// paint rather than being searched for again.
pub(super) struct PanePaint<'a, 'w> {
    store: &'a TranscriptStore,
    window: &'a PaintWindow<'w>,
    cache: &'a mut RowCache,
    buf: &'a mut Buffer,
    clock_cells: Vec<ClockCell>,
}

// endregion: --- Types

// region:    --- Constructors

impl<'a, 'w> PanePaint<'a, 'w> {
    pub(super) fn new(
        store: &'a TranscriptStore,
        window: &'a PaintWindow<'w>,
        cache: &'a mut RowCache,
        buf: &'a mut Buffer,
    ) -> Self {
        Self {
            store,
            window,
            cache,
            buf,
            clock_cells: Vec::new(),
        }
    }

    /// The cells whose glyph reads the frame clock, in buffer coordinates.
    pub(super) fn into_clock_cells(self) -> Vec<ClockCell> {
        self.clock_cells
    }
}

// endregion: --- Constructors

// region:    --- TranscriptBackend

impl TranscriptBackend for PanePaint<'_, '_> {
    /// Encode one planned block at its rect: its own rows when the block is a
    /// boundary, and the entry the block belongs to when it is an entry's.
    fn paint_item(&mut self, planned: &PlannedItem, theme: &Theme) {
        if planned.entry.is_none() {
            self.paint_spacer(planned, theme);
        } else {
            self.paint_entry(planned, theme);
        }
    }
}

// endregion: --- TranscriptBackend

// region:    --- Paint

/// Paint the pane's boot chrome at `top`: the banner block the pane opens with,
/// its own empty row included, above the plan's own rows.
///
/// The block is no plan's: no entry owns it and no rule placed it, so it is encoded
/// here rather than walked with the plan. The rows are encoded like any other, so
/// the banner wears the ink its lane names. The chrome is the scrollable surface's
/// first rows, so the pane passes the rows still in view and `top` is where they
/// land; the plan's window starts on the row this block ends on.
pub(super) fn paint_chrome(
    buf: &mut Buffer,
    rows: &[RowIR],
    top: usize,
    width: usize,
    ctx: PaintCtx<'_>,
) {
    for (offset, row) in rows.iter().enumerate() {
        let Some(y) = top
            .checked_add(offset)
            .and_then(|row| u16::try_from(row).ok())
        else {
            continue;
        };
        encode_row(buf, y, width, row, ctx);
    }
}

impl PanePaint<'_, '_> {
    /// Copy one entry's window rows out of its canvas, rendering the canvas when
    /// the cache holds nothing for the entry's content, width and theme.
    ///
    /// The entry's own rows are the cache's business: the plan gave the block its
    /// rect and its entry, and a frame that changed nothing for the entry costs the
    /// copy alone.
    fn paint_entry(&mut self, planned: &PlannedItem, theme: &Theme) {
        let store = self.store;
        let Some(entry) = store.entries().get(planned.index) else {
            return;
        };
        let ctx = PaintCtx {
            theme,
            now_millis: self.window.now_millis,
        };
        paint_entry_rows(
            self.buf,
            planned,
            EntryPaint {
                entry,
                version: store.entry_version(planned.index),
                rail_expanded: store.is_reasoning_expanded(planned.index),
            },
            self.window,
            ctx,
            self.cache,
        );
        if let Some(cell) = planned.animated_indicator_cell(entry, self.window, theme) {
            self.clock_cells.push(cell);
        }
    }

    /// Encode a spacer block's rows at the rows the plan placed them on. A row the
    /// window does not show is skipped: the plan covers the whole frame, and the
    /// window is the part of it this frame paints.
    fn paint_spacer(&mut self, planned: &PlannedItem, theme: &Theme) {
        let ctx = PaintCtx {
            theme,
            now_millis: self.window.now_millis,
        };
        for (offset, row) in planned.rows.iter().enumerate() {
            let absolute = planned.rect.row.saturating_add(offset);
            if !self.window.contains(absolute) {
                continue;
            }
            let y = u16::try_from(self.window.buffer_row(absolute)).unwrap_or(u16::MAX);
            encode_row(self.buf, y, self.window.width, row, ctx);
        }
    }
}

// endregion: --- Paint
