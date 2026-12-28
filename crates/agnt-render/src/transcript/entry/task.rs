//! The task entry: one background task's call line.

use crate::transcript::ir::{ContentLine, Span, StyleHint};
use crate::transcript::renderer::ItemStatus;

// region:    --- Types

/// One background task's call line: the task, the subject it works on, and the
/// status its glyph carries.
///
/// One entry for the task's whole life, like [`ToolEntry`](super::ToolEntry): the
/// line is pushed once, and finishing mutates its `status` in place. What the
/// task produces — a compaction's streamed summary — renders below the line as
/// its own entries, so the call line itself is stable except for its glyph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskEntry {
    /// The task's name, as the line's emphasis: `Compaction`.
    pub name: String,
    /// The subject the task works on, as the line's muted tail: the compaction
    /// source, `auto`.
    pub summary: String,
    /// Where the task stands. The glyph animates from this in place.
    pub status: ItemStatus,
}

// endregion: --- Types

impl TaskEntry {
    /// The row the task's line draws: the task's name in emphasis and the
    /// subject it works on after the `·` separator.
    ///
    /// One composition, composed by the entry, so the same record cannot draw a
    /// different line where its status is known: the pane widget, the ANSI
    /// drawer, and the plain baseline all print this row.
    pub fn call_row(&self) -> ContentLine {
        ContentLine::from_spans(vec![
            Span::new(self.name.clone(), StyleHint::Emphasis),
            Span::new(format!(" · {}", self.summary), StyleHint::Muted),
        ])
    }
}
