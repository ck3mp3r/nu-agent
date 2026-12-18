//! The model table's shared fixture: a loop already typed into.

use crate::tty_loop::model::LoopModel;
use crate::tty_loop::test::support::{model, type_text};

// region:    --- Fixtures

/// A model whose draft holds `text`, cursor at the end.
pub(super) fn typed(text: &str) -> LoopModel {
    let mut model = model();
    type_text(&mut model, text);
    model
}

// endregion: --- Fixtures
