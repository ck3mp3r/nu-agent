//! The four pickers that resolve their popup through `modal_rect_for_panel`:
//! the models, reasoning-level, agent, and theme pickers. Each arm measures its
//! popup from its own rows and chrome, so the popup is only as tall as the
//! surface needs inside the kind's caps.
//!
//! The arms live in their own submodules; this module holds the column
//! constraints and indents they share.

// region:    --- Modules

mod agents;
mod levels;
mod models;
mod themes;

// endregion: --- Modules

use agnt_runtime::protocol::picker::{ModelPrice, PriceUnit};
use ratatui::layout::Constraint;

use crate::runtime::panels::picker_inner_height_for_rows;
use crate::view::TuiView;

// region:    --- Types

/// The models picker's column constraints: MODEL, CTX, PRICE, the active
/// marker, and the configured marker. Shared with the width unit test so the
/// asserted budgets are the rendered ones.
pub(in crate::runtime::render) const MODEL_PICKER_COLUMNS: [Constraint; 5] = [
    Constraint::Min(20),
    Constraint::Length(6),
    Constraint::Length(16),
    Constraint::Length(1),
    Constraint::Length(1),
];

/// Column spacing of the models picker table, matching the other pickers.
pub(in crate::runtime::render) const MODEL_PICKER_COLUMN_SPACING: u16 = 1;

/// The column the models picker's identity text starts at, counted from the
/// popup's inner edge: the two-cell selection gutter the table reserves for
/// every row plus the two-space indent the identity cell carries. The footer
/// text starts on it too, so the popup has one left edge for the selected row
/// and its footer. The provider heads start one step left, flush on the
/// selection gutter, which reads as the hierarchy step above the rows.
const MODEL_PICKER_TEXT_INDENT: u16 = 4;

/// The column the agent and session tables' first cell starts at, counted from
/// the popup's inner edge: the two-cell selection gutter the table reserves for
/// every row. The agent and session footers start on it too. The session rows
/// carry one further two-space step inside that column, under their day head.
pub(super) const LIST_TEXT_INDENT: u16 = 2;

// endregion: --- Types

// region:    --- TuiView

impl TuiView for ModelPrice {
    /// The cell's bytes: the input rate, a slash, then the output rate, each as
    /// dollars quoted per the unit the price carries. The rounding and the
    /// glyphs are this drawer's, so a format change lands in this file alone.
    fn price_cell(&self) -> String {
        match self.unit {
            PriceUnit::PerMillionTokens => format!("${:.2}/${:.2}", self.input, self.output),
        }
    }
}

// endregion: --- TuiView

// region:    --- Support

/// The popup height the picker footer ladder needs to hand a footer of
/// `footer_height` rows — gap row included — its rows: the ladder caps the
/// text rows, so the request is the inner height that reaches them plus the
/// two border rows.
pub(super) fn footer_ladder_height(footer_height: u16) -> u16 {
    picker_inner_height_for_rows(footer_height.saturating_sub(1)).saturating_add(2)
}

// endregion: --- Support
