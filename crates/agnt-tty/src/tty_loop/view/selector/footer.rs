//! The block's last row: the selected row's facts, where the TUI footers them.
//!
//! Only a pool whose footer says something its row does not already draw keeps one:
//! the model's footer is the identity a press applies, and a persona's is its name with
//! the sentence it carries.

// region:    --- Modules

use agnt_render::transcript::ir::StyleHint;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::selector::{RowFacts, SelectorModel};

use super::super::support::{INDENT, ellipsize};
use super::PLAIN;
use super::rows::painted;

// endregion: --- Modules

// region:    --- Functions

/// The selected row's facts on the block's last row, where the TUI footers them, or
/// `None` for a pool whose selected row the TUI footers with nothing the row does not
/// already draw.
///
/// The model's footer is the identity a press applies, and a persona's is its name
/// with the sentence it carries. The session picker's footer repeats the title its row
/// already draws, and the theme and level pickers footer nothing at all, so those
/// blocks end on their last row.
pub(super) fn footer_row(
    model: &SelectorModel,
    budget: usize,
    paint: &LoopPaint,
) -> Option<String> {
    let option = model.chosen()?;
    let text = match option.facts.as_ref()? {
        RowFacts::Model(_) => format!("{INDENT}{}", option.label),
        RowFacts::Agent(facts) if facts.description.is_empty() => option.label.clone(),
        RowFacts::Agent(facts) => format!("{} — {}", option.label, facts.description),
        RowFacts::Session(_) | RowFacts::Cell(_) => return None,
    };
    Some(painted(
        &format!("{PLAIN}{}", ellipsize(&text, budget)),
        StyleHint::Muted,
        paint,
    ))
}

// endregion: --- Functions
