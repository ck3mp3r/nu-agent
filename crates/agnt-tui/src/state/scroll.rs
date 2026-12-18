//! Scroll/viewport/pane-focus domain state: transcript scroll offset,
//! tail-follow, cursor row, viewport metrics, transcript selection, and pane
//! focus.

use super::StatusState;
use super::selection::TranscriptSelection;
use crate::interaction::reducer::VISUAL_REQUIRES_TRANSCRIPT_FOCUS_STATUS;
use ratatui::layout::{Position, Rect};

const TRANSCRIPT_PAGE_LINES: usize = 8;
const WHEEL_LINES: usize = 3;

/// The vim-style pane focus of the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneFocus {
    Transcript,
    Input,
}

/// Scroll-domain state extracted from `AppState`.
///
/// Every scroll/viewport/pane-focus decision routes through this struct. The
/// transcript renderer reports its computed viewport metrics via
/// [`ScrollState::sync_after_render`] at the end of each frame.
#[derive(Debug, Clone)]
pub struct ScrollState {
    pub scroll_offset: usize,
    pub following_tail: bool,
    pub cursor_visual_row: usize,
    pub viewport_height: usize,
    /// The rows the pane paints its boot chrome in: the scrollable surface's first
    /// rows, ahead of the plan's own.
    pub chrome_rows: usize,
    pub max_scroll: usize,
    /// The scrollable surface's rows: the pane's boot chrome and the plan's rows
    /// together, because the offset measures both.
    pub total_visual_rows: usize,
    pub selection: Option<TranscriptSelection>,
    pub pane_focus: PaneFocus,
    pub transcript_area: Rect,
}

impl Default for ScrollState {
    fn default() -> Self {
        Self {
            scroll_offset: 0,
            following_tail: true,
            cursor_visual_row: 0,
            viewport_height: 0,
            chrome_rows: 0,
            max_scroll: 0,
            total_visual_rows: 0,
            selection: None,
            pane_focus: PaneFocus::Input,
            transcript_area: Rect::default(),
        }
    }
}

/// Scroll-domain user actions, dispatched by the reducer.
/// `select` carries whether the input mode is Visual (selection extension).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAction {
    LineUp { select: bool },
    LineDown { select: bool },
    PageUp { select: bool },
    PageDown { select: bool },
    ToTop { select: bool },
    ToBottom { select: bool },
    WheelUp { select: bool },
    WheelDown { select: bool },
    FocusPaneLeft,
    FocusPaneRight,
}

impl ScrollState {
    // region:    --- Scroll action dispatch

    /// Reduce a scroll-domain action. Returns whether scroll state changed.
    /// The `select` flag is derived by the reducer from the input mode
    /// (orchestrator/input domain — not scroll state).
    pub fn reduce_scroll_action(&mut self, action: ScrollAction) -> bool {
        match action {
            ScrollAction::LineUp { select } => self.reduce_scroll_line_up(select),
            ScrollAction::LineDown { select } => self.reduce_scroll_line_down(select),
            ScrollAction::PageUp { select } => self.reduce_scroll_page_up(select),
            ScrollAction::PageDown { select } => self.reduce_scroll_page_down(select),
            ScrollAction::ToTop { select } => self.reduce_scroll_to_top(select),
            ScrollAction::ToBottom { select } => self.reduce_scroll_to_bottom(select),
            ScrollAction::WheelUp { select } => self.reduce_scroll_wheel_up(select),
            ScrollAction::WheelDown { select } => self.reduce_scroll_wheel_down(select),
            ScrollAction::FocusPaneLeft => self.reduce_focus_pane_left(),
            ScrollAction::FocusPaneRight => self.reduce_focus_pane_right(),
        }
    }

    fn reduce_scroll_line_up(&mut self, select: bool) -> bool {
        if self.following_tail {
            self.scroll_offset = self.max_scroll;
            self.following_tail = false;
        }
        self.cursor_visual_row = self.cursor_visual_row.saturating_sub(1);
        if select && let Some(sel) = &mut self.selection {
            sel.set_cursor(self.cursor_visual_row);
        }
        let scroll_margin = (self.viewport_height / 3).max(1);
        if self.cursor_visual_row < self.scroll_offset + scroll_margin {
            self.scroll_offset = self.scroll_offset.saturating_sub(1);
        }
        true
    }

    fn reduce_scroll_line_down(&mut self, select: bool) -> bool {
        if self.following_tail {
            self.scroll_offset = self.max_scroll;
            self.following_tail = false;
        }
        let max_visual_row = self.total_visual_rows.saturating_sub(1);
        self.cursor_visual_row = self.cursor_visual_row.saturating_add(1).min(max_visual_row);
        if select && let Some(sel) = &mut self.selection {
            sel.set_cursor(self.cursor_visual_row);
        }
        let scroll_margin = (self.viewport_height / 3).max(1);
        let viewport_bottom = self
            .scroll_offset
            .saturating_add(self.viewport_height)
            .saturating_sub(scroll_margin);
        if self.cursor_visual_row >= viewport_bottom {
            self.scroll_offset = self.scroll_offset.saturating_add(1);
        }
        true
    }

    fn reduce_scroll_page_up(&mut self, select: bool) -> bool {
        if self.following_tail {
            self.scroll_offset = self.max_scroll;
            self.following_tail = false;
        }
        let page = TRANSCRIPT_PAGE_LINES.max(1);
        self.cursor_visual_row = self.cursor_visual_row.saturating_sub(page);
        if select && let Some(sel) = &mut self.selection {
            sel.set_cursor(self.cursor_visual_row);
        }
        let scroll_margin = (self.viewport_height / 3).max(1);
        if self.cursor_visual_row < self.scroll_offset + scroll_margin {
            self.scroll_offset = self.scroll_offset.saturating_sub(page);
        }
        true
    }

    fn reduce_scroll_page_down(&mut self, select: bool) -> bool {
        if self.following_tail {
            self.scroll_offset = self.max_scroll;
            self.following_tail = false;
        }
        let page = TRANSCRIPT_PAGE_LINES.max(1);
        let max_visual_row = self.total_visual_rows.saturating_sub(1);
        self.cursor_visual_row = self
            .cursor_visual_row
            .saturating_add(page)
            .min(max_visual_row);
        if select && let Some(sel) = &mut self.selection {
            sel.set_cursor(self.cursor_visual_row);
        }
        let scroll_margin = (self.viewport_height / 3).max(1);
        let viewport_bottom = self
            .scroll_offset
            .saturating_add(self.viewport_height)
            .saturating_sub(scroll_margin);
        if self.cursor_visual_row >= viewport_bottom {
            self.scroll_offset = self.scroll_offset.saturating_add(page);
        }
        true
    }

    fn reduce_scroll_to_top(&mut self, select: bool) -> bool {
        if self.following_tail {
            self.scroll_offset = self.max_scroll;
            self.following_tail = false;
        }
        self.cursor_visual_row = 0;
        self.scroll_offset = 0;
        if select && let Some(sel) = &mut self.selection {
            sel.move_cursor_to_top();
        }
        true
    }

    fn reduce_scroll_to_bottom(&mut self, select: bool) -> bool {
        self.cursor_visual_row = self.total_visual_rows.saturating_sub(1);
        if select && let Some(sel) = &mut self.selection {
            sel.move_cursor_to_bottom(self.total_visual_rows.saturating_sub(1));
        }
        self.scroll_transcript_to_bottom();
        true
    }

    fn reduce_scroll_wheel_up(&mut self, select: bool) -> bool {
        let before = self.scroll_snapshot();
        for _ in 0..WHEEL_LINES {
            self.reduce_scroll_line_up(select);
        }
        before != self.scroll_snapshot()
    }

    fn reduce_scroll_wheel_down(&mut self, select: bool) -> bool {
        let before = self.scroll_snapshot();
        for _ in 0..WHEEL_LINES {
            self.reduce_scroll_line_down(select);
        }
        if self.cursor_visual_row == self.total_visual_rows.saturating_sub(1) {
            self.following_tail = true;
        }
        before != self.scroll_snapshot()
    }

    fn reduce_focus_pane_left(&mut self) -> bool {
        self.focus_prev_pane();
        true
    }

    fn reduce_focus_pane_right(&mut self) -> bool {
        self.focus_next_pane();
        true
    }

    // endregion: --- Scroll action dispatch

    // region:    --- Visual mode selection

    /// Attempts to start a visual-mode selection at the cursor row. Returns
    /// false when the transcript pane is not focused (the status line explains
    /// why); true when the selection started. The phase guard and the input
    /// mode transition stay with the reducer (orchestrator/input domains).
    pub fn enter_visual_mode(&mut self, status: &mut StatusState) -> bool {
        if self.pane_focus != PaneFocus::Transcript {
            status
                .message
                .set_message(VISUAL_REQUIRES_TRANSCRIPT_FOCUS_STATUS);
            return false;
        }
        self.selection = Some(TranscriptSelection::new(self.cursor_visual_row));
        true
    }

    /// Takes the active selection and returns its normalized inclusive visual
    /// row range, clearing the selection. Returns None when no selection is
    /// active. The payload itself is built by the caller from the transcript
    /// model (transcript + theme domains), so the range is viewport-independent.
    pub fn yank_selection(&mut self) -> Option<(usize, usize)> {
        let sel = self.selection.take()?;
        Some(sel.normalized_range())
    }

    // endregion: --- Visual mode selection

    // region:    --- Render sync

    /// Applies the viewport metrics computed by the transcript renderer during
    /// the current frame: the scrollable surface's total rows, derived max scroll,
    /// and the tail-follow cursor pin (the cursor rides the last visual row while
    /// following the tail). Returns the clamped max scroll offset for the
    /// renderer's effective-offset computation.
    ///
    /// The total is the scrollable surface's: the pane's boot chrome rows and the
    /// plan's rows together, because the offset measures both.
    pub fn sync_after_render(&mut self, total_visual_rows: usize) -> usize {
        self.total_visual_rows = total_visual_rows;
        let max_scroll = total_visual_rows.saturating_sub(self.viewport_height);
        self.max_scroll = max_scroll;
        if self.following_tail {
            let pinned_row = total_visual_rows.saturating_sub(1);
            self.cursor_visual_row = pinned_row;
            if let Some(sel) = &mut self.selection {
                sel.set_cursor(pinned_row);
            }
        }
        max_scroll
    }

    // endregion: --- Render sync

    // region:    --- Scroll helpers

    /// Whether a terminal cell coordinate falls inside the transcript pane as
    /// laid out by the last render. Before the first render the stored area is
    /// empty, so every point is outside.
    pub fn contains_transcript_point(&self, column: u16, row: u16) -> bool {
        self.transcript_area.contains(Position::new(column, row))
    }

    /// The transcript row a frame row covers, as the last render placed it.
    ///
    /// `None` for a row outside the pane or for one of the boot chrome's rows: the
    /// chrome is the scrollable surface's first rows and names no transcript entry.
    pub(crate) fn transcript_visual_row(&self, row: u16) -> Option<usize> {
        let top = self.transcript_area.y;
        if row < top || row >= self.transcript_area.bottom() {
            return None;
        }
        self.plan_row(self.scroll_offset + usize::from(row - top))
    }

    /// The transcript row a scroll-domain row names, when that row is one of the
    /// transcript's.
    ///
    /// The boot chrome holds the scroll domain's first rows and the store's rows
    /// start after them, so every read the store answers translates here.
    pub(crate) fn plan_row(&self, joint_row: usize) -> Option<usize> {
        joint_row.checked_sub(self.chrome_rows)
    }

    pub fn scroll_transcript_line_up(&mut self) {
        self.following_tail = false;
        self.scroll_offset = self.scroll_offset.saturating_sub(1);
    }

    pub fn scroll_transcript_line_down(&mut self) {
        self.following_tail = false;
        self.scroll_offset = self.scroll_offset.saturating_add(1);
        // clamped to max_scroll at render time
    }

    pub fn scroll_transcript_page_up(&mut self, page_lines: usize) {
        self.following_tail = false;
        self.scroll_offset = self.scroll_offset.saturating_sub(page_lines.max(1));
    }

    pub fn scroll_transcript_page_down(&mut self, page_lines: usize) {
        self.following_tail = false;
        self.scroll_offset = self.scroll_offset.saturating_add(page_lines.max(1));
        // clamped to max_scroll at render time
    }

    pub fn scroll_transcript_to_top(&mut self) {
        self.following_tail = false;
        self.scroll_offset = 0;
    }

    pub fn scroll_transcript_to_bottom(&mut self) {
        self.following_tail = true;
    }

    pub fn focus_prev_pane(&mut self) {
        self.pane_focus = match self.pane_focus {
            PaneFocus::Transcript => PaneFocus::Input,
            PaneFocus::Input => PaneFocus::Transcript,
        };
    }

    pub fn focus_next_pane(&mut self) {
        self.pane_focus = match self.pane_focus {
            PaneFocus::Transcript => PaneFocus::Input,
            PaneFocus::Input => PaneFocus::Transcript,
        };
    }

    // endregion: --- Scroll helpers

    // region:    --- Support

    /// Snapshot of the scroll state the renderer observes, with the offset
    /// clamped the same way the renderer clamps it. Two equal snapshots mean an
    /// action produced no visible change.
    fn scroll_snapshot(&self) -> (usize, bool, usize) {
        (
            self.cursor_visual_row,
            self.following_tail,
            self.scroll_offset.min(self.max_scroll),
        )
    }

    // endregion: --- Support
}
