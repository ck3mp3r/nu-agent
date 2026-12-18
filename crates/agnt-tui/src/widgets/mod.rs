//! The TUI rendering backend: one `agnt_render::TranscriptBackend` implementation
//! that encodes the family row stream into cells, and the style vocabulary it
//! resolves the stream's names onto.

// region:    --- Modules

use agnt_render::Theme;

mod backend;
mod style;
pub(crate) mod text;

pub use backend::RatatuiBackend;
pub(crate) use backend::encode_row;

// endregion: --- Modules

// region:    --- Types

/// Per-frame paint inputs: the theme and the clock a row's status glyph reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PaintCtx<'a> {
    pub theme: &'a Theme,
    pub now_millis: u128,
}

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/widgets/cross_target.rs"]
mod cross_target_test;

#[cfg(test)]
#[path = "../../test/widgets/test.rs"]
mod test;

// endregion: --- Tests
