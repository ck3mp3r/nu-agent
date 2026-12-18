//! Plain-text backend: flat text, no lanes, no backgrounds, no backend-added
//! margins.
//!
//! Two uses: plain logging output, and the baseline for cross-backend golden
//! tests — its output is the content every styled backend must carry.

use crate::transcript::markdown::rendered_line_to_plain_text;

use crate::backend::TranscriptBackend;
use crate::planner::PlannedItem;
use crate::theme::Theme;

// region:    --- Types

/// The plain backend's output: one flat text row per visual row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlainBackend {
    lines: Vec<String>,
}

impl PlainBackend {
    /// Rows written so far.
    pub fn output(&self) -> &[String] {
        &self.lines
    }

    /// Number of rows written so far.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The output as one newline-joined string.
    pub fn to_text(&self) -> String {
        self.lines.join("\n")
    }

    /// Drop every row, so the backend can paint a new frame.
    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

impl TranscriptBackend for PlainBackend {
    /// The item's rows as flat text, one line per row, in paint order.
    fn paint_item(&mut self, planned: &PlannedItem, _theme: &Theme) {
        self.lines.extend(
            planned
                .rows
                .iter()
                .map(|row| rendered_line_to_plain_text(&row.line)),
        );
    }
}

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../test/plain.rs"]
mod plain_test;

// endregion: --- Tests
