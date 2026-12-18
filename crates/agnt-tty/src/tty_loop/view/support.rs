//! The views' placement arithmetic: the glyph columns the block views share, and
//! how a row is centered, cut, padded, and wrapped.
//!
//! Every measure here is in display columns, because that is what a terminal wraps
//! on, and every row it produces is plain text: a view decides the bytes here and
//! hands the row to the seam to paint.

use crate::tty_loop::composer::ComposerModel;
use crate::tty_loop::paint::{char_width, display_width};

// region:    --- Types

/// The composer's caret, drawn where the next character lands.
pub(super) const CURSOR: char = '▏';

/// The composer's mode indicator: this surface edits in insert mode, so the
/// column always says so — the frame draws the TUI's `❯ ` column.
pub(super) const INSERT: &str = "❯ ";

/// The frame's rules and corners, as the TUI's rounded container border draws
/// them.
pub(super) const RULE: char = '─';
pub(super) const TOP_LEFT: char = '╭';
pub(super) const TOP_RIGHT: char = '╮';
pub(super) const BOTTOM_LEFT: char = '╰';
pub(super) const BOTTOM_RIGHT: char = '╯';
pub(super) const SIDE: char = '│';

/// The indent every block row opens with.
pub(crate) const INDENT: &str = "  ";

/// The column the status block keeps inside the pane's own edge.
///
/// The TUI paints its footer inside an inner rect one column in from the pane, so a
/// status row opens on the column the composer's own text opens on. The rows here
/// keep that alignment.
const STATUS_INNER_INSET: u16 = 1;

// endregion: --- Types

// region:    --- Pane

/// `block` as the pane draws it: every row led by the pane's shared side margin.
pub(crate) fn inset(block: &str, columns: u16) -> String {
    let margin = usize::from(agnt_render::layout::pane_side_margin(columns));
    led(block, margin)
}

/// `block` as the status block draws it: every row led by the pane's side margin
/// and the one column the block keeps inside its own edge.
pub(crate) fn status_inset(block: &str, columns: u16) -> String {
    let margin = usize::from(agnt_render::layout::pane_side_margin(columns) + STATUS_INNER_INSET);
    led(block, margin)
}

// endregion: --- Pane

// region:    --- Functions

/// The draft as the frame draws it: the caret where the next character lands.
fn composed(model: &ComposerModel) -> String {
    let mut text = String::with_capacity(model.draft().len() + 3);
    for (index, ch) in model.draft().chars().enumerate() {
        if index == model.cursor() {
            text.push(CURSOR);
        }
        text.push(ch);
    }
    if model.cursor() >= model.draft().chars().count() {
        text.push(CURSOR);
    }
    text
}

/// The rows the frame draws the draft on, and the row the caret sits on.
///
/// The caret is a cell of the drawn text, so it takes a row the same way the
/// characters do: the row it lands on is the row the text up to it ends on, because
/// a row's break is decided by the row's own content and nothing past the caret can
/// pull the caret back onto an earlier one. That row is what lets the frame choose
/// the window that keeps the caret in view, from the draft, the caret, and the rows
/// the wrap produced — the window is derived and never stored.
pub(super) fn composed_rows(model: &ComposerModel, width: usize) -> (Vec<String>, usize) {
    let text = composed(model);
    let rows = wrap_width(&text, width);
    let upto: String = text.chars().take(model.cursor() + 1).collect();
    let caret = wrap_width(&upto, width).len().saturating_sub(1);
    (rows, caret)
}

/// `row` centered on `width` columns, cut when it is wider than the terminal.
pub(super) fn center(row: &str, width: usize) -> String {
    let row = truncate_width(row, width);
    let padding = width.saturating_sub(display_width(&row)) / 2;
    format!("{}{row}", " ".repeat(padding))
}

/// The rows `text` soft-wraps into at `width` display columns.
///
/// A newline in the text is the writer's own break: every logical line takes its
/// own rows. Inside one line the break falls at a word boundary — the last space
/// that fits — and only a word wider than the whole row is broken by character,
/// because no boundary can hold it.
///
/// A width of zero has no column to wrap at, so the text stays one row and the
/// frame's own truncation decides what of it is drawn.
pub(crate) fn wrap_width(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![text.to_string()];
    }
    text.split('\n')
        .flat_map(|line| wrap_row(line, width))
        .collect()
}

/// `text` cut at `width` display columns.
pub(super) fn truncate_width(text: &str, width: usize) -> String {
    let mut cut = String::with_capacity(text.len());
    let mut column = 0;
    for ch in text.chars() {
        let cells = char_width(ch);
        if column + cells > width {
            break;
        }
        cut.push(ch);
        column += cells;
    }
    cut
}

/// `text` cut to `width` display columns, its last column given to the ellipsis
/// when anything had to go: a cell says it was cut, never silently.
pub(crate) fn ellipsize(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if display_width(text) <= width {
        return text.to_string();
    }
    let mut cut = truncate_width(text, width - 1);
    cut.push('…');
    cut
}

/// `text` right-aligned in exactly `width` display columns.
pub(super) fn cell_right(text: &str, width: usize) -> String {
    let text = truncate_width(text, width);
    let padding = width.saturating_sub(display_width(&text));
    format!("{}{text}", " ".repeat(padding))
}

/// `text` cut or padded to exactly `width` display columns.
pub(crate) fn fit(text: &str, width: usize) -> String {
    let mut fitted = truncate_width(text, width);
    fitted.push_str(&" ".repeat(width.saturating_sub(display_width(&fitted))));
    fitted
}

// endregion: --- Functions

// region:    --- Support

/// `block` led by `columns` blank columns: a block keeps every one of its rows on the
/// column its first row opens on.
fn led(block: &str, columns: usize) -> String {
    if columns == 0 {
        return block.to_string();
    }
    let lead = " ".repeat(columns);
    block
        .split('\n')
        .map(|row| format!("{lead}{row}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One logical line's rows, breaking at the last space that fits.
fn wrap_row(line: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::with_capacity(line.len() / width + 1);
    let mut rest = line;
    while display_width(rest) > width {
        let mut used = 0;
        let mut fits = 0;
        let mut space = None;
        for (offset, ch) in rest.char_indices() {
            let cells = char_width(ch);
            if used + cells > width {
                break;
            }
            used += cells;
            fits = offset + ch.len_utf8();
            if ch == ' ' {
                space = Some(offset);
            }
        }
        // A line that opens on a space keeps it: only a boundary past the first
        // cell can end a row, and a word wider than the row is broken by character.
        let (end, skip) = match space {
            Some(at) if at > 0 => (at, 1),
            _ => (fits, 0),
        };
        if end == 0 {
            break;
        }
        rows.push(rest[..end].to_string());
        rest = &rest[(end + skip).min(rest.len())..];
    }
    rows.push(rest.to_string());
    rows
}

// endregion: --- Support
