//! The rows one paint shows: a window of eight that keeps the highlight inside it.
//!
//! A pool shorter than the window paints all of its rows and the window starts at the
//! first; a longer one scrolls, so the highlighted row is never the row off screen.

// region:    --- Modules

use crate::tty_loop::selector::SelectorRow;

// endregion: --- Modules

// region:    --- Types

/// How many selector rows one paint shows.
const WINDOW: usize = 8;

// endregion: --- Types

// region:    --- Functions

/// Where the painted window starts: the highlight kept inside it.
pub(super) fn window_start(rows: &[SelectorRow<'_>], chosen: usize) -> usize {
    if rows.len() <= WINDOW {
        return 0;
    }
    (chosen + 1).saturating_sub(WINDOW)
}

/// The rows the window shows, top to bottom.
pub(super) fn window<'a>(rows: &'a [SelectorRow<'a>], chosen: usize) -> &'a [SelectorRow<'a>] {
    let start = window_start(rows, chosen);
    &rows[start..(start + WINDOW).min(rows.len())]
}

// endregion: --- Functions
