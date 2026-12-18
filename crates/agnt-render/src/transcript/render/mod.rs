//! A transcript family's rows, in the shared IR.
//!
//! One source of shape for every surface: a family emits its rows here, once,
//! and each surface walks the same stream through its own encoder. Nothing in
//! this module knows a target — no cell, no escape — so a family's gutter, its
//! wrap budget and its spacers exist in exactly one place.

// region:    --- Modules

mod family;
mod row;
mod support;
mod wrap;

pub use row::{FamilyRender, RowContext, RowIR};

#[cfg(test)]
#[path = "../../../test/transcript/render.rs"]
mod render_test;

// endregion: --- Modules
