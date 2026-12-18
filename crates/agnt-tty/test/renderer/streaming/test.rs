//! Stderr renderer streaming tests.
//!
//! The suite is split into topical sub-files. Shared imports live here; each
//! sub-file pulls them in with `use super::*;`.

// region:    --- Modules

#[path = "compaction.rs"]
mod compaction;

#[path = "markdown.rs"]
mod markdown;

#[path = "reasoning.rs"]
mod reasoning;

#[path = "stopped.rs"]
mod stopped;

#[path = "text.rs"]
mod text;

#[path = "tool_and_usage.rs"]
mod tool_and_usage;

#[path = "verbosity.rs"]
mod verbosity;

// endregion: --- Modules

use crate::renderer::{RenderInput, UiRenderer};
use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{
    CompactionRecord, CompactionSource, InferenceId, InferenceRecord, NoticeKind, SessionRecord,
    ToolCall, ToolOutcome, ToolRecord, TurnRecord, Usage,
};

use super::StderrUiRenderer;
use crate::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_render::{Theme, ThemeName};

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// Draw one record through `renderer`, so every fixture reads the same.
pub(super) fn draw<R: UiRenderer>(renderer: &mut R, record: SessionRecord) {
    renderer.draw(RenderInput::Record(&record));
}

/// Draw one narration datum through `renderer`.
pub(super) fn narrate<R: UiRenderer>(renderer: &mut R, event: NarrationEvent) {
    renderer.draw(RenderInput::Narration(&event));
}

/// The theme a renderer paints with here: the resolved default the CLI passes,
/// Catppuccin Mocha.
pub(super) fn mocha_theme() -> Theme {
    Theme::from(&ThemeName::CatppuccinMocha.resolve())
}

/// The bytes with every escape sequence and the carriage return the spinner
/// clear leaves dropped: the text a reader sees.
pub(super) fn strip(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => {
                // A CSI sequence ends at the first byte in the final-byte range.
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) && next != '[' {
                        break;
                    }
                }
            }
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}

/// A writer the test keeps a handle on, so the printed bytes can be read
/// between chunks instead of only after the renderer is dropped.
#[derive(Clone, Default)]
pub(super) struct SharedSink(std::rc::Rc<std::cell::RefCell<Vec<u8>>>);

impl SharedSink {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Everything written so far, as text.
    pub(super) fn snapshot(&self) -> String {
        String::from_utf8(self.0.borrow().clone()).unwrap_or_default()
    }
}

impl std::io::Write for SharedSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// endregion: --- Test Support
