//! The block's rows: one per option, each cut to the paint width the block resolves.
//!
//! A row answers two things — the text it draws and the ink it wears — and the block
//! decides where it sits. The cells are the TUI's table read back as text, so a row
//! holds the same columns the TUI holds at the same width.

// region:    --- Modules

use agnt_render::catalog::SectionRow;
use agnt_render::transcript::ir::{ContentLine, StyleHint};
use agnt_runtime::protocol::picker::{ModelPrice, PriceUnit};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::selector::{
    AgentRowFacts, ModelRowFacts, RowFacts, SelectorKind, SelectorOption, SelectorRow,
};
use crate::view::TtyView;

use super::super::support::{INDENT, cell_right, ellipsize, fit, truncate_width};
use super::metrics::{
    ACTIVE_MARK, CONFIGURED_MARK, CONTEXT_CELL, MARKER_CELL, MODEL_INDENT, PALETTE_SPACING,
    PICKER_CELL_RESERVE, PICKER_COLUMN_MIN, PRICE_CELL, SESSION_INDENT, agent_columns,
    palette_columns, table_column_of,
};

// endregion: --- Modules

// region:    --- Functions

/// One row painted in `hint`: the seam decides the bytes, and a colours-off paint is
/// the text alone.
pub(super) fn painted(row: &str, hint: StyleHint, paint: &LoopPaint) -> String {
    ContentLine::single(row.to_string(), hint).styled_line(paint.use_color, &paint.theme)
}

/// One row's cells, and the ink it wears.
///
/// A head answers no press, so it never wears the focus ink; a model row the session
/// no longer fits wears the dim ink, and the active model never dims because it is
/// not a switch target.
pub(super) fn row_cells(
    kind: SelectorKind,
    row: &SelectorRow<'_>,
    active: &str,
    agent: Option<&str>,
    consumed: Option<u64>,
    selected: bool,
    budget: usize,
) -> (String, StyleHint) {
    let option = match row {
        SectionRow::Head(label) => {
            return (truncate_width(label, budget), StyleHint::SectionHead);
        }
        SectionRow::Row(option) => option,
    };
    let focus = if selected {
        StyleHint::Focus
    } else {
        StyleHint::Normal
    };
    match &option.facts {
        Some(RowFacts::Model(facts)) => {
            let is_active = option.label == active;
            let text = model_row(&option.label, facts, is_active, budget);
            let hint = if selected {
                StyleHint::Focus
            } else if !is_active && unavailable(facts, consumed) {
                StyleHint::Muted
            } else {
                StyleHint::Normal
            };
            (text, hint)
        }
        Some(RowFacts::Agent(facts)) => {
            let is_active = agent == Some(option.label.as_str());
            let text = agent_row(&option.label, facts, is_active, budget);
            (text, focus)
        }
        Some(RowFacts::Session(facts)) => {
            let title = facts.title.as_deref().unwrap_or_default();
            let cell = budget.saturating_sub(SESSION_INDENT);
            let text = format!("{INDENT}{}", ellipsize(title, cell));
            (text.trim_end().to_string(), focus)
        }
        Some(RowFacts::Cell(display)) => (cell_row(display, budget), focus),
        None if kind == SelectorKind::Launcher => (launcher_row(option, budget), focus),
        None => (truncate_width(&selector_row(option), budget), focus),
    }
}

// endregion: --- Functions

// region:    --- TtyView

impl TtyView for ModelPrice {
    /// The price cell's bytes: the input rate, a slash, then the output rate, each
    /// in dollars quoted per the unit the price carries — the TUI's cell, to the
    /// cent. The rounding and the glyphs are this drawer's, so a format change lands
    /// in this file alone.
    fn price_cell(&self) -> String {
        match self.unit {
            PriceUnit::PerMillionTokens => format!("${:.2}/${:.2}", self.input, self.output),
        }
    }
}

// endregion: --- TtyView

// region:    --- Support

/// One model row's cells, in the TUI's column order: the identity one step in,
/// then the context window, the price, and the two markers.
///
/// A field the row does not hold keeps an empty cell — the cell the TUI draws — and
/// the row's trailing blanks are cut, so a row with no facts ends after its identity
/// instead of trailing spaces nobody can see.
fn model_row(label: &str, facts: &ModelRowFacts, active: bool, available: usize) -> String {
    let Some(table) = table_column_of(available) else {
        let indent = available.saturating_sub(MODEL_INDENT);
        return format!("{INDENT}{}", truncate_width(label, indent));
    };
    let identity = format!("{INDENT}{}", ellipsize(label, table - MODEL_INDENT));
    let price = facts.cost.map(|cost| cost.price_cell()).unwrap_or_default();
    let cells = [
        fit(&identity, table),
        cell_right(&context_cell(facts.context_window), CONTEXT_CELL),
        cell_right(&price, PRICE_CELL),
        cell_right(if active { ACTIVE_MARK } else { "" }, MARKER_CELL),
        cell_right(
            if facts.configured {
                CONFIGURED_MARK
            } else {
                ""
            },
            MARKER_CELL,
        ),
    ];
    cells.join(" ").trim_end().to_string()
}

/// One persona row's cells: the name, the description, and the active mark.
///
/// A description the persona does not carry keeps an empty cell, and the row's
/// trailing blanks are cut: a persona with no sentence ends after its name.
fn agent_row(name: &str, facts: &AgentRowFacts, active: bool, available: usize) -> String {
    let Some((name_column, description_column)) = agent_columns(available) else {
        return ellipsize(name, available);
    };
    let cells = [
        fit(&ellipsize(name, name_column), name_column),
        fit(
            &ellipsize(&facts.description, description_column),
            description_column,
        ),
        cell_right(if active { ACTIVE_MARK } else { "" }, MARKER_CELL),
    ];
    cells.join(" ").trim_end().to_string()
}

/// One single-column row: the word its column names, cut to the cell the TUI's table
/// resolves for it — the paint width less the selection column and one spacing cell.
fn cell_row(display: &str, available: usize) -> String {
    let cell = available
        .saturating_sub(PICKER_CELL_RESERVE)
        .max(PICKER_COLUMN_MIN.min(available));
    ellipsize(display, cell)
}

/// The context window's cell: the window in thousands, as the TUI quotes it.
fn context_cell(window: Option<u32>) -> String {
    window
        .map(|tokens| format!("{}k", tokens / 1000))
        .unwrap_or_default()
}

/// Whether the session's newest call no longer fits the row's window.
///
/// An option nothing reports a window for is never dimmed: an absent fact is not a
/// full one.
fn unavailable(facts: &ModelRowFacts, consumed: Option<u64>) -> bool {
    consumed
        .zip(facts.context_window.map(u64::from))
        .is_some_and(|(consumed, window)| consumed >= window)
}

/// One palette row's text: the label, and its sentence beside it.
fn selector_row(row: &SelectorOption) -> String {
    if row.summary.is_empty() {
        return row.label.clone();
    }
    format!("{}  {}", row.label, row.summary)
}

/// One launcher row's cells, in the TUI's palette order: the action in its fixed column,
/// then its sentence in the Summary column.
///
/// Under the pair's floor the action label alone is drawn: this surface's rule is that a
/// row never reaches past the paint width, so a table that cannot hold both columns keeps
/// the one a press applies.
fn launcher_row(row: &SelectorOption, available: usize) -> String {
    let Some((action, summary)) = palette_columns(available) else {
        return ellipsize(&row.label, available);
    };
    let cells = [
        fit(&ellipsize(&row.label, action), action),
        ellipsize(&row.summary, summary),
    ];
    cells
        .join(&" ".repeat(PALETTE_SPACING))
        .trim_end()
        .to_string()
}

// endregion: --- Support
