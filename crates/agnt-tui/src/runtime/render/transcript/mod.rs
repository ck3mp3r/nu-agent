//! The transcript pane: the frame plan painted through the pane's encoder.
//!
//! The pane owns the two things no entry widget can know: the scroll window and the
//! cursor slot with the selection overlay. The frame's rows — every block's rect,
//! the spacer rows between neighbours, and the trailing rows after the last entry —
//! are the store's frame plan's, so the pane reads them and decides nothing.
//!
//! One entry's own rows — its canvas, the rows the window copies out of it, and
//! the cell whose glyph names the frame clock — live in [`entry_paint`]. The plan's
//! encoder, which asks the cache for an unchanged entry and the plan for a spacer,
//! lives in [`plan_paint`].

// region:    --- Modules

mod entry_paint;
mod plan_paint;

use plan_paint::{PanePaint, paint_chrome};

// endregion: --- Modules

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState};

use agnt_render::Theme;
use agnt_render::transcript::render::RowContext;

use crate::rendering::theme::TuiTheme;
use crate::runtime::render::clock_cells::ClockCell;
use crate::runtime::render::row_cache::RowCache;
use crate::state::{InputMode, PaneFocus, TranscriptStore};
use crate::view::TuiView;
use crate::widgets::PaintCtx;

use crate::runtime::RuntimeCoordinator;

impl RuntimeCoordinator {
    pub(crate) fn render_transcript_pane(
        &mut self,
        frame: &mut ratatui::Frame,
        transcript_content_area: Rect,
        transcript_list_area: Rect,
        transcript_following_tail: bool,
        transcript_scroll_offset: usize,
        rendered_scroll_offset: &mut Option<usize>,
    ) -> Vec<ClockCell> {
        frame.render_widget(Clear, transcript_content_area);
        frame.render_widget(
            Block::default().style(Style::default().bg(self.theme.base)),
            transcript_content_area,
        );
        if transcript_content_area.height == 0 {
            return Vec::new();
        }
        let width = transcript_list_area.width as usize;
        let pane_height = transcript_list_area.height as usize;
        if width == 0 || pane_height == 0 {
            return Vec::new();
        }

        // The pane's boot chrome is the scrollable surface's first rows: the
        // banner the session opened with and the empty row it closes on, above the
        // plan's own rows. The offset measures both — chrome and plan — so the
        // banner leaves the viewport as the transcript grows past it, exactly as a
        // first item would, instead of standing pinned above the scrolled plan.
        let chrome =
            self.state
                .boot_chrome
                .rows(&RowContext::new(width, false, self.frame_clock_millis));
        let chrome_rows = chrome.len();

        // Settle the height index before anything reads it: a wholesale rebuild
        // when the width changed, and the one re-measure a streamed fold left
        // pending — so a burst of chunks costs one measurement per frame.
        self.state.transcript.ensure_memo(width);

        let total_visual_rows = self.state.transcript.total_visual_rows();
        let scrollable_rows = chrome_rows.saturating_add(total_visual_rows);
        self.state.scroll.viewport_height = pane_height;
        self.state.scroll.chrome_rows = chrome_rows;
        let max_scroll = self.state.scroll.sync_after_render(scrollable_rows);
        let effective_offset: usize = if transcript_following_tail {
            max_scroll
        } else {
            transcript_scroll_offset.min(max_scroll)
        };
        *rendered_scroll_offset = Some(effective_offset);
        // When following tail, sync_after_render keeps the cursor at the
        // last visual row; when not tailing, cursor_visual_row is
        // user-controlled — untouched.

        // Bottom-align content shorter than the viewport: the padding splits
        // evenly above and below the surface — the chrome and the plan together — so
        // a fresh session's logo sits just above the input box.
        let top_pad = pane_height.saturating_sub(scrollable_rows) / 2;

        // The paint maps the visible rows through the joint domain: the chrome rows
        // below the offset paint first, the plan's window starts at the first plan
        // row in view, and the chrome rows already scrolled off sit above it.
        let chrome_in_view = chrome.get(effective_offset..).unwrap_or_default();
        let window = PaintWindow {
            theme: &self.theme,
            width,
            first_row: effective_offset.saturating_sub(chrome_rows),
            height: pane_height.saturating_sub(chrome_in_view.len()),
            top: top_pad.saturating_add(chrome_in_view.len()),
            now_millis: self.frame_clock_millis,
        };

        let mut canvas = Buffer::empty(Rect::new(
            0,
            0,
            u16::try_from(width).unwrap_or(u16::MAX),
            u16::try_from(pane_height).unwrap_or(u16::MAX),
        ));
        paint_chrome(
            &mut canvas,
            chrome_in_view,
            top_pad,
            width,
            PaintCtx {
                theme: &Theme::from(&self.theme.palette),
                now_millis: self.frame_clock_millis,
            },
        );
        let clock_cells =
            self.state
                .transcript
                .paint_transcript_rows(&window, &mut self.row_cache, &mut canvas);
        blit(frame.buffer_mut(), &canvas, transcript_list_area);

        // Post-render buffer manipulation: the mouse selection's cells, styled per
        // cell. The selection anchors on content, so its rows are plan rows and the
        // same [`PaintWindow`] places them; the chrome's own rows — which name no plan
        // row — fall outside it and stay unpainted. The mouse selection is its own
        // state, so it paints in every input mode (Q2).
        if let Some(selection) = &self.state.scroll.cell_selection {
            Self::apply_cell_selection_highlight(
                frame.buffer_mut(),
                transcript_list_area,
                selection,
                &self.state.transcript,
                &window,
                self.theme.selection_bg,
            );
        }

        // Post-render buffer manipulation: apply selection highlight to visual rows.
        // The keyboard's Visual selection keeps its row highlight (Q4). The
        // selection's rows are the scroll domain's; the window's are the plan's,
        // so the chrome's own rows — which name no plan row — are dropped here.
        if self.state.input.mode == InputMode::Visual
            && let Some(sel) = &self.state.scroll.selection
        {
            let (sel_start, sel_end) = sel.normalized_range();
            if let Some(sel_end) = self.state.scroll.plan_row(sel_end) {
                let sel_start = self.state.scroll.plan_row(sel_start).unwrap_or(0);
                Self::apply_selection_highlight(
                    frame.buffer_mut(),
                    transcript_list_area,
                    sel_start,
                    sel_end,
                    &window,
                    self.theme.selection_bg,
                );
            }
        }

        // Overlay > cursor indicator at the correct screen position. The
        // backend paints the cursor slot blank, so the pane owns it. The row
        // comes from the same [`PaintWindow`] the paint used, so the marker
        // rides the window's `top` padding with its own content row. The cursor
        // is a scroll-domain row, so only a plan row carries the marker: the
        // chrome's rows are no row of the transcript's to mark.
        if self.state.scroll.pane_focus == PaneFocus::Transcript
            && (self.state.input.mode == InputMode::Normal
                || self.state.input.mode == InputMode::Visual)
            && let Some(cursor_row) = self
                .state
                .scroll
                .plan_row(self.state.scroll.cursor_visual_row)
            && window.contains(cursor_row)
            && let Ok(buffer_row) = u16::try_from(window.buffer_row(cursor_row))
        {
            let cursor_screen_y = transcript_list_area.y.saturating_add(buffer_row);
            frame.render_widget(
                Paragraph::new(Line::from(Span::styled("> ", self.theme.focus))),
                Rect::new(transcript_list_area.x, cursor_screen_y, 2, 1),
            );
        }

        if scrollable_rows > pane_height {
            let mut scrollbar_state = ScrollbarState::new(max_scroll).position(effective_offset);
            frame.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(None)
                    .end_symbol(None)
                    .thumb_symbol("┃")
                    .thumb_style(self.theme.focus)
                    .track_style(self.theme.subtle_meta),
                transcript_content_area,
                &mut scrollbar_state,
            );
        }

        clock_cells
            .into_iter()
            .map(|cell| cell.offset(transcript_list_area))
            .collect()
    }
}

// region:    --- Paint

/// One paint pass's frame-wide inputs: the width, the absolute row window,
/// where that window lands in the target buffer, and the frame clock the rows
/// read.
pub(crate) struct PaintWindow<'a> {
    pub theme: &'a TuiTheme,
    pub width: usize,
    /// Absolute row that lands on buffer row `top`.
    pub first_row: usize,
    /// Rows of absolute transcript content the buffer shows.
    pub height: usize,
    /// Buffer row that hosts `first_row`.
    pub top: usize,
    /// The frame clock the rows read: an in-progress indicator cycles with it.
    pub now_millis: u128,
}

impl PaintWindow<'_> {
    /// Whether the absolute row `row` falls inside the shown window.
    pub(crate) fn contains(&self, row: usize) -> bool {
        row >= self.first_row && row < self.first_row.saturating_add(self.height)
    }

    /// The buffer row that hosts the absolute row `row`.
    pub(crate) fn buffer_row(&self, row: usize) -> usize {
        self.top + row.saturating_sub(self.first_row)
    }
}

impl TuiView for TranscriptStore {
    /// Paint the transcript window into `buf`.
    ///
    /// Pure apart from the frame clock: no scroll state, no terminal. The pane and
    /// the yank path both render through it, so the visible frame and the copied
    /// text cannot drift apart.
    ///
    /// The rows are the store's frame plan's: the window is a range of the plan's
    /// absolute rows, and the encoder paints the blocks that range covers. Nothing
    /// here plans, measures or places a row.
    ///
    /// `cache` carries each entry's painted rows from one frame to the next. It is
    /// a memo, never a source of truth: the bytes are the same whether a frame
    /// blits a parked canvas or re-renders the entry.
    ///
    /// Returns the cells whose glyph reads the frame clock, in buffer coordinates.
    fn paint_transcript_rows(
        &self,
        window: &PaintWindow<'_>,
        cache: &mut RowCache,
        buf: &mut Buffer,
    ) -> Vec<ClockCell> {
        if window.width == 0 || window.height == 0 {
            return Vec::new();
        }
        let plan = self.frame_plan();
        let paint_theme = Theme::from(&window.theme.palette);
        // A width or theme that moved since the last frame drops every parked
        // canvas, before this frame reads one.
        cache.begin_frame(window.width, paint_theme);
        let mut backend = PanePaint::new(self, window, cache, buf);
        plan.paint(&mut backend, &paint_theme);
        backend.into_clock_cells()
    }
}

/// Copy `canvas` into `target` at `area`. Only painted cells travel: an
/// untouched canvas cell must not erase the pane's background.
///
/// A widget paints content, not the pane's base surface: a cell whose
/// background is reset leaves the target's background in place, so the pane's
/// base fill survives under every lane gutter and every prose glyph.
pub(super) fn blit(target: &mut Buffer, canvas: &Buffer, area: Rect) {
    for y in 0..canvas.area.height {
        for x in 0..canvas.area.width {
            let Some(cell) = canvas.cell((x, y)) else {
                continue;
            };
            if *cell == Cell::EMPTY {
                continue;
            }
            let position = Position {
                x: area.x.saturating_add(x),
                y: area.y.saturating_add(y),
            };
            let Some(slot) = target.cell_mut(position) else {
                continue;
            };
            let background = slot.bg;
            *slot = cell.clone();
            if cell.bg == Color::Reset {
                slot.set_bg(background);
            }
        }
    }
}

// endregion: --- Paint
