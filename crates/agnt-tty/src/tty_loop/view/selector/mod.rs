//! The selector block: its query line, its hint, its section heads, and the rows the
//! query leaves.
//!
//! Every picker draws the TUI's table as text. The model pool draws the identity cell
//! with its one-step indent, the context window and the price right-aligned in their
//! own cells, the active `*` and the configured `◆`, and the column names over them;
//! the persona pool draws `Agent | Description | A`; the session pool draws the stored
//! title one step under its day head; and the theme and level pools draw the one word
//! their column names. The selected row's facts close the block where the TUI footers
//! them.
//!
//! One row per option at a fixed indent, and no row reaches past the paint width, so
//! a growing query cannot make the block wrap and the query line paints exactly once per
//! frame. A table's facts drop before its identity does: the block cuts one row per
//! option, and a row that cut the identity would hide which row a press applies.
//!
//! A section's head answers no press: the highlight indexes the options alone, so the
//! heads cost the selection nothing.

// region:    --- Modules

mod footer;
mod header;
mod metrics;
mod rows;
mod window;

use agnt_render::catalog::SessionDay;
use agnt_render::transcript::ir::StyleHint;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::selector::{SelectorKind, SelectorModel};
use crate::tty_loop::status::LoopStatus;

use self::footer::footer_row;
use self::header::header_row;
use self::metrics::MARKER_WIDTH;
use self::rows::{painted, row_cells};
use self::window::{window, window_start};

use super::support::truncate_width;

// endregion: --- Modules

// region:    --- Types

/// The marker in front of a selector's highlighted row.
const HIGHLIGHT: &str = "❯ ";

/// The marker in front of the rows around it.
const PLAIN: &str = "  ";

// endregion: --- Types

// region:    --- Functions

/// The selector block: its query line, its hint, the heads the rows make, the rows
/// themselves, and the selected row's facts beneath them.
///
/// The first row is `Query: {query}`, the line the TUI's pickers open with, and never a
/// title naming the pool: the user opened this picker, so the block says what the query
/// selects instead of repeating which pool it is. The hint a picker carries, the column
/// header and the options follow it top-down, and the selected row's facts close it.
///
/// A pool that holds no row at all is not a pool the query emptied — it is a picker this
/// mode has no data for — and it says so in the table's own words, under the same query
/// line the filled state draws, instead of looking like a picker that never opened.
///
/// `status` carries the facts a row's own state is read from: the model and the
/// persona the session runs as, and what its newest call spent. They are the loop's,
/// not the catalog's, because a pool built at startup would keep marking the row the
/// session opened on. `now_millis` is the host's clock reading, which a session's day
/// heads are labelled against.
pub(crate) fn view_selector(
    model: &SelectorModel,
    status: &LoopStatus,
    columns: u16,
    paint: &LoopPaint,
    now_millis: u128,
) -> String {
    let width = usize::from(columns);
    let budget = width.saturating_sub(MARKER_WIDTH);
    let mut block = query_row(model.query(), width, paint);
    if let Some(hint) = model.kind().hint() {
        block.push('\n');
        block.push_str(&painted(
            &truncate_width(hint, width),
            StyleHint::Muted,
            paint,
        ));
    }
    let walk = model.block(SessionDay::at(now_millis));
    let chosen = walk.selected_or_first().unwrap_or_default();
    let rows = walk.rows;
    if rows.is_empty() {
        block.push('\n');
        block.push_str(&empty_row(model.kind(), width, paint));
        return block;
    }
    if let Some(header) = header_row(model.kind(), budget, paint) {
        block.push('\n');
        block.push_str(&header);
    }
    let start = window_start(&rows, chosen);
    let active = status.active_model().model.as_str();
    let agent = status.agent();
    let consumed = status.consumed_tokens();
    for (offset, row) in window(&rows, chosen).iter().enumerate() {
        let selected = start + offset == chosen;
        let marker = if selected { HIGHLIGHT } else { PLAIN };
        let (text, hint) = row_cells(model.kind(), row, active, agent, consumed, selected, budget);
        block.push('\n');
        block.push_str(&painted(format!("{marker}{text}").trim_end(), hint, paint));
    }
    if let Some(footer) = footer_row(model, budget, paint) {
        block.push('\n');
        block.push_str(&footer);
    }
    block
}

// endregion: --- Functions

// region:    --- Support

/// The query line: the literal prefix and the query the picker is narrowed by, exactly as
/// the TUI's popup hint row spells it, cut at the paint width so the block cannot wrap.
fn query_row(query: &str, width: usize, paint: &LoopPaint) -> String {
    let row = truncate_width(&format!("Query: {query}"), width);
    painted(row.trim_end(), StyleHint::Muted, paint)
}

/// The row a picker draws under its query line when nothing is left to pick: the words its
/// picker says, or the palette's own for a command no filter matched.
fn empty_row(kind: SelectorKind, width: usize, paint: &LoopPaint) -> String {
    let message = kind.empty_state().unwrap_or("no rows");
    painted(&truncate_width(message, width), StyleHint::Muted, paint)
}

// endregion: --- Support
