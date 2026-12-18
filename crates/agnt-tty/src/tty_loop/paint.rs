//! The paint's arithmetic: how many terminal rows a block takes, which pane row
//! the live region stands on, and the bytes that erase it.
//!
//! A block is what a view returns: rows separated by `\n`, each one as wide as
//! the view chose. A terminal wraps any row whose display width reaches the
//! columns it has, so a block's *logical* rows and its *physical* rows differ
//! whenever a row is too wide. Every count here is physical: a count short by the
//! wrapped rows leaves the surplus on screen, and the next frame paints under it.
//!
//! The region is addressed, never climbed to. The host records the absolute pane
//! row the live region's first row stands on and erases from there, so no stored
//! count can disagree with what the terminal holds: a reflow, a scroll, or a write
//! the host did not make moves the rows, and a jump to a row still lands on them.
//!
//! Display width, not character count, is the measure: a glyph may take two
//! cells or none, and a row's byte length says nothing about its rows.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

// region:    --- Types

/// The bytes that empty the viewport and home the cursor: what a resize rewrites
/// from.
///
/// The scrollback is the terminal's, and this leaves it alone — the rows already
/// scrolled off stay where the reflow put them.
pub(crate) const CLEAR_VIEWPORT: &str = "\x1b[H\x1b[2J";

// endregion: --- Types

// region:    --- Functions

/// The physical rows `block` occupies on a terminal `columns` wide.
///
/// An empty block still occupies the one row the cursor stands on.
pub(crate) fn block_rows(block: &str, columns: u16) -> usize {
    let width = usize::from(columns.max(1));
    block.split('\n').map(|row| row_rows(row, width)).sum()
}

/// The bytes that erase the live region: stand the cursor on `origin_row` of the
/// pane and clear to the end of the screen.
///
/// The address is absolute, which is what makes the clear exact wherever the
/// terminal put the region: a relative climb would name the block as it was
/// painted, and every reflow would leave it naming rows no longer there.
pub(crate) fn erase_to(origin_row: usize) -> String {
    format!("\x1b[{origin_row};1H\x1b[J")
}

/// The pane row the live region starts on once `written` rows are printed above
/// it from `origin_row`.
///
/// A printed row ends with a line feed, so the cursor stands on the row below the
/// last one written. A print that runs past the pane's last row scrolled the pane,
/// and no row below its last exists: the region starts on the bottom row and
/// scrolls as it is written.
pub(crate) fn origin_below(origin_row: usize, written: usize, pane_rows: usize) -> usize {
    (origin_row + written).clamp(1, pane_rows.max(1))
}

/// The pane row the live region's first row stands on after it is written from
/// `origin_row`: unchanged while the block fits, lifted by the scroll when it does
/// not.
///
/// The live block carries no trailing line feed, so its last physical row is the
/// row the cursor ends on. A last row past the pane's bottom scrolled the pane by
/// the overflow, which carried the block's first row up with it; a block taller
/// than the pane keeps the pane's last rows only, and the clear starts from the
/// pane's own first row.
pub(crate) fn origin_live(origin_row: usize, rows: usize, pane_rows: usize) -> usize {
    let pane_rows = pane_rows.max(1);
    if origin_row + rows.saturating_sub(1) <= pane_rows {
        return origin_row;
    }
    pane_rows.saturating_sub(rows).saturating_add(1).max(1)
}

/// The block's bytes, each row returned to column one first.
///
/// Raw mode leaves a newline meaning "down one row, same column", so a row that
/// follows a newline starts under the end of the row above it unless it carries
/// its own `\r`. The last row carries no newline: the cursor ends on it, which is
/// the row [`origin_live`] measures from.
pub(crate) fn block_bytes(block: &str) -> String {
    let mut bytes = String::with_capacity(block.len() + block.len() / 8 + 2);
    for (index, row) in block.split('\n').enumerate() {
        if index > 0 {
            bytes.push('\n');
        }
        bytes.push('\r');
        bytes.push_str(row);
    }
    bytes
}

/// The columns `text` takes on the terminal.
///
/// `chars().count()` is the wrong measure twice over: a wide glyph takes two
/// columns, and a combining mark takes none.
pub(crate) fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

/// The columns one character takes, as a terminal cell count.
///
/// A control character has no cell of its own; it contributes nothing rather than
/// making the measure fail.
pub(crate) fn char_width(ch: char) -> usize {
    UnicodeWidthChar::width(ch).unwrap_or(0)
}

// endregion: --- Functions

// region:    --- Support

/// The rows one logical row takes once the terminal wraps it.
fn row_rows(row: &str, width: usize) -> usize {
    cells(row).div_ceil(width).max(1)
}

/// The columns `text` takes on the terminal, ignoring the escapes a styled row
/// carries: an escape paints, it occupies no cell.
///
/// A row a view painted is measured for the region it takes, so the measure has
/// to see what the terminal sees — the glyphs, never the SGR runs around them.
fn cells(text: &str) -> usize {
    let mut width = 0usize;
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if chars.next() == Some('[') {
                for next in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&next) {
                        break;
                    }
                }
            }
            continue;
        }
        width += UnicodeWidthChar::width(ch).unwrap_or(0);
    }
    width
}

// endregion: --- Support
