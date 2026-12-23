//! Scroll/viewport/pane-focus domain state: transcript scroll offset,
//! tail-follow, cursor row, viewport metrics, transcript selection, and pane
//! focus.
//!
//! The state lives here; its actions, its viewport geometry and its selections live
//! in the topical sub-files, each an `impl ScrollState` block.

// region:    --- Modules

mod action;
mod geometry;
mod selection;

// endregion: --- Modules

use super::selection::{CellSelection, TranscriptSelection};
use ratatui::layout::Rect;

const TRANSCRIPT_PAGE_LINES: usize = 8;
const WHEEL_LINES: usize = 3;
/// The rows one autoscroll tick scrolls at most: the speed scales from one row just
/// outside the transcript's edge up to this far out (Q20).
const MAX_AUTOSCROLL_ROWS: usize = 5;

/// The autoscroll a held pointer asks for: the rows one tick scrolls and the way it
/// goes (Q17, Q20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AutoscrollStep {
    /// Rows one tick scrolls: one just outside the edge, up to [`MAX_AUTOSCROLL_ROWS`]
    /// far out.
    pub(crate) rows: usize,
    /// Whether the pane scrolls toward the transcript's start rather than its end.
    pub(crate) up: bool,
}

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
    /// The keyboard's Visual selection: whole rows, unchanged in this pass (Q4).
    pub selection: Option<TranscriptSelection>,
    /// The mouse's selection: cells anchored to content (Q1, Q7). The two
    /// selections are never both active (Q6).
    pub(crate) cell_selection: Option<CellSelection>,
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
            cell_selection: None,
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
