//! The scroll domain's actions: the vim keymap's scroll and pane-focus actions, the
//! row-scroll seams the wheel and the autoscroll tick move, and the snapshot that
//! tells whether an action changed anything visible.

use super::{PaneFocus, ScrollAction, ScrollState, TRANSCRIPT_PAGE_LINES, WHEEL_LINES};

// region:    --- Scroll action dispatch

impl ScrollState {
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
}

// endregion: --- Scroll action dispatch

// region:    --- Scroll helpers

impl ScrollState {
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
