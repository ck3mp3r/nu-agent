//! The table's measurements: the cells each column spends, the floors the TUI's solver
//! pins, and the width the two multi-column tables resolve to.
//!
//! Every figure here is read back from the TUI's own table, so a row resolves the cells
//! the TUI resolves for it at the same paint width.

// region:    --- Types

/// The columns a selector row spends on its marker and the gap after it.
pub(super) const MARKER_WIDTH: usize = 2;

/// The marker a row carries when it is the session's active model or persona.
pub(super) const ACTIVE_MARK: &str = "*";

/// The marker a row carries when this configuration declares the model.
pub(super) const CONFIGURED_MARK: &str = "◆";

/// The identity cell's indent inside its column: one hierarchy step under the
/// section head above it.
pub(super) const MODEL_INDENT: usize = 2;

/// The MODEL column's floor: below it the table drops the facts and keeps the
/// identity alone.
const MODEL_COLUMN_MIN: usize = 20;

/// The CTX cell's width: the window in thousands, right-aligned.
pub(super) const CONTEXT_CELL: usize = 6;

/// The PRICE cell's width: the two rates, right-aligned.
pub(super) const PRICE_CELL: usize = 16;

/// One marker cell's width: the active and configured glyphs take one each.
pub(super) const MARKER_CELL: usize = 1;

/// The cells the model table spends on the gaps between its five columns.
const COLUMN_GAPS: usize = 4;

/// The cells the model facts take beside the identity's column.
const FACTS_WIDTH: usize = CONTEXT_CELL + PRICE_CELL + MARKER_CELL * 2 + COLUMN_GAPS;

/// The Agent column's floor, as the TUI's table constraint states it.
const AGENT_NAME_MIN: usize = 12;

/// The Description column's floor, as the TUI's table constraint states it.
const AGENT_DESCRIPTION_MIN: usize = 20;

/// The cells the persona table spends on the gaps between its three columns.
const AGENT_GAPS: usize = 2;

/// The columns the persona table spends outside what its two `Min` columns share: the
/// active mark and the gaps.
const AGENT_FIXED: usize = MARKER_CELL + AGENT_GAPS;

/// The session row's indent inside its cell: one hierarchy step under the day head
/// above it.
pub(super) const SESSION_INDENT: usize = 2;

/// The single-column pools' floor, as the TUI's table constraint states it.
pub(super) const PICKER_COLUMN_MIN: usize = 12;

/// The cell the TUI's single-column tables reserve beyond the column: the selection
/// column and one spacing cell, less the marker this block draws in its own column.
pub(super) const PICKER_CELL_RESERVE: usize = 1;

/// The launcher's Action column: the fixed width the TUI's palette table gives the
/// action labels.
const ACTION_COLUMN: usize = 8;

/// The launcher's column spacing: the cells the TUI's palette table puts between its two
/// columns.
pub(super) const PALETTE_SPACING: usize = 2;

/// The Summary column's floor, as the TUI's palette table states it.
const SUMMARY_COLUMN_MIN: usize = 12;

// endregion: --- Types

// region:    --- Functions

/// The MODEL column's width in `available` cells, when the table fits there.
///
/// `None` under the column's floor: the facts drop before the identity does, so a
/// row keeps its identity and loses its cells.
pub(super) fn table_column_of(available: usize) -> Option<usize> {
    let table = available.checked_sub(FACTS_WIDTH)?;
    (table >= MODEL_COLUMN_MIN).then_some(table)
}

/// The persona table's two `Min` columns in `available` cells, when the table fits
/// there.
///
/// The two columns share what the active mark and the gaps leave, and a column whose
/// share falls under its floor is pinned there while the other absorbs the remainder —
/// the split the TUI's table solver resolves, so the Description cell holds its twenty
/// columns at the width the pane pins it at.
pub(super) fn agent_columns(available: usize) -> Option<(usize, usize)> {
    let shared = available.checked_sub(AGENT_FIXED)?;
    if shared < AGENT_NAME_MIN + AGENT_DESCRIPTION_MIN {
        return None;
    }
    let description = (shared / 2)
        .max(AGENT_DESCRIPTION_MIN)
        .min(shared - AGENT_NAME_MIN);
    Some((shared - description, description))
}

/// The palette's two columns in `available` cells, resolved as the TUI's table solver
/// resolves them: the Action column keeps its fixed eight cells while they fit, and the
/// Summary column never falls under its twelve-cell floor, so a table narrower than the
/// pair pins that floor and the Action column takes the remainder.
///
/// `None` only when the floor and the spacing leave no cells at all: this surface drops the
/// column it cannot hold instead of drawing a row past the paint width.
pub(super) fn palette_columns(available: usize) -> Option<(usize, usize)> {
    let summary = available
        .saturating_sub(ACTION_COLUMN + PALETTE_SPACING)
        .max(SUMMARY_COLUMN_MIN);
    let action = available.checked_sub(summary + PALETTE_SPACING)?;
    Some((action.min(ACTION_COLUMN), summary))
}

// endregion: --- Functions
