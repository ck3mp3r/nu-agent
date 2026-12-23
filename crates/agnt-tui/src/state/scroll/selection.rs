//! The scroll domain's selections: the keyboard's Visual row selection, the mouse's
//! cell selection, and the autoscroll a held pointer outside the pane asks for.

use super::super::StatusState;
use super::super::mouse::PointerCell;
use super::super::selection::{CellHit, CellSelection, CellUnit, TranscriptSelection};
use super::super::transcript_store::TranscriptStore;
use super::{AutoscrollStep, MAX_AUTOSCROLL_ROWS, PaneFocus, ScrollState};
use crate::interaction::reducer::VISUAL_REQUIRES_TRANSCRIPT_FOCUS_STATUS;

// region:    --- Visual mode selection

impl ScrollState {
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
        self.cell_selection = None;
        self.selection = Some(TranscriptSelection::new(self.cursor_visual_row));
        true
    }

    /// Anchors the selection a press opened: the transcript takes the focus, the
    /// tail-follow clears, and the selection covers the unit the press matched —
    /// the cell under the pointer for one press, the word or blank run for two
    /// (Q19, Q22), the whole row for three (Q1).
    ///
    /// With `extend` set the anchor already held stays and the selection reaches the
    /// unit's far end (Q21); without it the press starts a new selection. Returns
    /// whether any of it changed state.
    ///
    /// A mouse press owns this composite because no keymap covers it: the keyboard
    /// enters Visual with the transcript already focused, so it sets no focus.
    pub(crate) fn press_cell_at(&mut self, hit: &CellHit, unit: CellUnit, extend: bool) -> bool {
        let before = (self.pane_focus, self.following_tail, self.cell_selection);
        self.pane_focus = PaneFocus::Transcript;
        self.following_tail = false;
        let (start, end) = hit.unit_range(unit);
        let reached = hit.anchor_at(end.saturating_sub(1));
        match &mut self.cell_selection {
            Some(selection) if extend => selection.set_cursor(reached),
            _ => self.cell_selection = Some(CellSelection::over(hit, start, end)),
        }
        before != (self.pane_focus, self.following_tail, self.cell_selection)
    }

    /// Extends the active selection to the cells a drag reached: its cursor moves to
    /// the far end of the unit the gesture matched (Q13). Returns whether the
    /// selection moved; with no selection active there is nothing to extend.
    pub(crate) fn drag_cell_at(&mut self, hit: &CellHit, unit: CellUnit) -> bool {
        let (_, end) = hit.unit_range(unit);
        let reached = hit.anchor_at(end.saturating_sub(1));
        match &mut self.cell_selection {
            Some(selection) if selection.cursor != reached => {
                selection.set_cursor(reached);
                true
            }
            _ => false,
        }
    }

    /// Clears every selection the scroll domain carries: the keyboard's row
    /// selection and the mouse's cell selection are one selection at a time (Q6).
    pub(crate) fn clear_selection(&mut self) {
        self.selection = None;
        self.cell_selection = None;
    }

    /// Takes the mouse selection away, leaving the keyboard's row selection alone
    /// (Q14). Returns whether one was active.
    pub(crate) fn clear_cell_selection(&mut self) -> bool {
        self.cell_selection.take().is_some()
    }

    /// Takes the active selection and returns its normalized inclusive visual
    /// row range, clearing the selection. Returns None when no selection is
    /// active. The payload itself is built by the caller from the transcript
    /// model (transcript + theme domains), so the range is viewport-independent.
    pub fn yank_selection(&mut self) -> Option<(usize, usize)> {
        let sel = self.selection.take()?;
        Some(sel.normalized_range())
    }
}

// endregion: --- Visual mode selection

// region:    --- Drag autoscroll

impl ScrollState {
    /// The autoscroll step a held pointer at `pointer` asks for, when that pointer
    /// rests outside the transcript's rows: above the pane or below it, over the
    /// input box and the status bar included (Q17). One row just outside the edge,
    /// up to [`MAX_AUTOSCROLL_ROWS`] rows far out (Q20); `None` inside the pane.
    pub(crate) fn autoscroll_step(&self, pointer: PointerCell) -> Option<AutoscrollStep> {
        let top = usize::from(self.transcript_area.y);
        let bottom = usize::from(self.transcript_area.bottom());
        let row = usize::from(pointer.row);
        if row < top {
            Some(AutoscrollStep {
                rows: (top - row).min(MAX_AUTOSCROLL_ROWS),
                up: true,
            })
        } else if row >= bottom {
            Some(AutoscrollStep {
                rows: (row + 1 - bottom).min(MAX_AUTOSCROLL_ROWS),
                up: false,
            })
        } else {
            None
        }
    }

    /// Applies one autoscroll tick for a held pointer: the pane scrolls by the
    /// pointer's step, and the selection extends to the pane's edge row in the
    /// pointer's column, clamped to the transcript's width (Q17, Q20).
    ///
    /// The extension goes through [`ScrollState::drag_cell_at`], the seam a pointer
    /// step uses, so a tick and a step cannot disagree about the extension unit.
    /// Returns whether the scroll offset or the selection moved.
    pub(crate) fn tick_autoscroll(
        &mut self,
        store: &TranscriptStore,
        pointer: PointerCell,
        unit: CellUnit,
    ) -> bool {
        let Some(step) = self.autoscroll_step(pointer) else {
            return false;
        };
        if self.transcript_area.width == 0 || self.transcript_area.height == 0 {
            return false;
        }
        let before = (self.scroll_offset, self.cell_selection);
        for _ in 0..step.rows {
            if step.up {
                self.scroll_transcript_line_up();
            } else {
                self.scroll_transcript_line_down();
            }
        }
        let edge_row = if step.up {
            self.transcript_area.y
        } else {
            self.transcript_area.bottom().saturating_sub(1)
        };
        let column = pointer
            .column
            .clamp(self.transcript_area.x, self.transcript_area.right() - 1);
        if let Some(hit) = self.hit_test(store, column, edge_row) {
            self.drag_cell_at(&hit, unit);
        }
        before != (self.scroll_offset, self.cell_selection)
    }
}

// endregion: --- Drag autoscroll
