//! The block's head: the column names over the cells they name.
//!
//! The names are the TUI's own, taken from the picker catalog, and a table the paint
//! width cannot hold drops its head with the cells it named.

// region:    --- Modules

use agnt_render::catalog::picker::{
    AGENT_HEADER, LEVEL_HEADER, MODEL_HEADER, PALETTE_HEADER, THEME_HEADER,
};
use agnt_render::transcript::ir::StyleHint;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::selector::SelectorKind;

use super::super::support::{cell_right, ellipsize, fit};
use super::PLAIN;
use super::metrics::{
    CONTEXT_CELL, MARKER_CELL, PALETTE_SPACING, PRICE_CELL, agent_columns, palette_columns,
    table_column_of,
};
use super::rows::painted;

// endregion: --- Modules

// region:    --- Functions

/// The table's header row: the column names over the cells they name.
///
/// `None` for a table whose columns the paint width cannot hold, and for the two pools
/// the TUI's header does not name: the session list's heads are its days, and the
/// palette's row is the command itself.
pub(super) fn header_row(kind: SelectorKind, budget: usize, paint: &LoopPaint) -> Option<String> {
    let row = match kind {
        SelectorKind::Model => {
            let table = table_column_of(budget)?;
            let cells = [
                fit(MODEL_HEADER[0], table),
                cell_right(MODEL_HEADER[1], CONTEXT_CELL),
                cell_right(MODEL_HEADER[2], PRICE_CELL),
            ];
            format!("{PLAIN}{}", cells.join(" ").trim_end())
        }
        SelectorKind::Agent => {
            let (name_column, description_column) = agent_columns(budget)?;
            let cells = [
                fit(AGENT_HEADER[0], name_column),
                fit(AGENT_HEADER[1], description_column),
                cell_right(AGENT_HEADER[2], MARKER_CELL),
            ];
            format!("{PLAIN}{}", cells.join(" ").trim_end())
        }
        SelectorKind::Theme => format!("{PLAIN}{}", THEME_HEADER[0]),
        SelectorKind::ModelLevel => format!("{PLAIN}{}", LEVEL_HEADER[0]),
        SelectorKind::Launcher => {
            let (action, summary) = palette_columns(budget)?;
            let cells = [
                fit(PALETTE_HEADER[0], action),
                ellipsize(PALETTE_HEADER[1], summary),
            ];
            format!(
                "{PLAIN}{}",
                cells.join(&" ".repeat(PALETTE_SPACING)).trim_end()
            )
        }
        SelectorKind::Session | SelectorKind::Palette => return None,
    };
    Some(painted(&row, StyleHint::Muted, paint))
}

// endregion: --- Functions
