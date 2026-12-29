//! Shared imports for the runtime picker test modules.
//!
//! Holds the imports and the helper re-exports every topical picker test file
//! needs. Sub-files pull them in with `use super::*;`.

pub(super) use crate::runtime::render;
pub(super) use crate::runtime::status::help_test::{
    agent_picker_row_cells_for_test, model_picker_row_cells_for_test,
};
pub(super) use crate::runtime::test_driver::RenderLoopDriver;
pub(super) use crate::state::{ActivePicker, AppState};
pub(super) use agnt_runtime::protocol::picker::{ModelPrice, PriceUnit};

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// A price quoted per million tokens, as the runtime ships one.
pub(super) fn price_per_mtok(input: f64, output: f64) -> ModelPrice {
    ModelPrice {
        input,
        output,
        unit: PriceUnit::PerMillionTokens,
    }
}

pub(super) use crate::runtime::test::support::{rendered_popup, rendered_popup_rect};

// endregion: --- Test Support
