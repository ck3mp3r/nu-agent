//! The reasoning entry: a model's rail while the call thinks, then its one-liner.

use super::tool::ToolEntry;
use crate::transcript::ir::{ContentLine, Span, StyleHint};
use crate::transcript::renderer::ItemStatus;

// region:    --- Types

/// A model's reasoning rail: the live spinner while the call thinks, then the
/// settled one-liner.
///
/// One entry for a call's whole reasoning, like [`ToolEntry`]: the settle morphs
/// its `status` and fills `thinking` in place, so no companion row is pushed and
/// the spinner never outlives the call. The entry carries no expansion flag and
/// no timing of its own beyond the producer's measure: whether the full text
/// shows is the surface's selection state, and the one-liner reads the call's
/// own elapsed time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReasoningEntry {
    /// Where the reasoning stands. The glyph animates from `InProgress`; the
    /// settle moves it to a terminal status.
    pub status: ItemStatus,
    /// The reasoning text the blocks carried, or `None` while the call streams
    /// and when every block was redacted. The collapsed line's elapsed measure
    /// sits beside it, and the expansion draws this text.
    pub thinking: Option<String>,
    /// Whether the provider withheld the text: the settled line then reads the
    /// withheld placeholder instead of an elapsed measure.
    pub redacted: bool,
    /// How long the call spent thinking, as the producer measured it from its
    /// first reasoning delta to its settle. `None` while the call streams, when
    /// it streamed no delta, and on a replayed session.
    pub elapsed_millis: Option<u64>,
}

/// The label a reasoning rail's one-liner carries: the entry's own word for the
/// row it draws, so every surface prints the same one.
const REASONING_NAME: &str = "Thinking";

// endregion: --- Types

impl ReasoningEntry {
    /// The rail's one-liner: the name and, beside it, the `⏱` measure the
    /// producer recorded or the withheld placeholder.
    ///
    /// One composition, composed by the entry, so the same record cannot draw a
    /// different rail where its measure is known: the pane widget, the ANSI
    /// drawer, and the plain baseline all print this row.
    pub fn call_row(&self) -> ContentLine {
        let summary = self.summary();
        let mut spans = vec![Span::new(REASONING_NAME.to_string(), StyleHint::Emphasis)];
        if !summary.is_empty() {
            spans.push(Span::new(format!(" · {summary}"), StyleHint::Muted));
        }
        ContentLine::from_spans(spans)
    }

    /// The full thinking text, one content line per source line. A closed rail,
    /// a withheld block, and a call that streamed no delta have no text to draw:
    /// the one-liner is the whole entry.
    pub(crate) fn expansion(&self, expanded: bool) -> Vec<ContentLine> {
        if !expanded {
            return Vec::new();
        }
        let Some(text) = self.thinking.as_deref() else {
            return Vec::new();
        };
        text.lines()
            .map(|line| ContentLine::single(line.to_string(), StyleHint::Muted))
            .collect()
    }

    /// The text a settled line shows after the name: the call's elapsed thinking
    /// time under the `⏱` glyph, or the withheld placeholder for a redacted block.
    ///
    /// The measure is the producer's; formatting it with its glyph is the drawer's.
    /// A rail that measured nothing — still streaming, or replayed from a store
    /// that keeps no timing — carries no summary at all, so the line is the name
    /// alone.
    pub fn summary(&self) -> String {
        if self.thinking.is_none() && self.redacted {
            return "thinking withheld".to_string();
        }
        self.elapsed_millis
            .map(|millis| format!("⏱ {}", ToolEntry::format_elapsed(millis)))
            .unwrap_or_default()
    }
}
