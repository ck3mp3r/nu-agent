//! The message entry: user or assistant prose and the footer facts it carries.

use super::footer::FooterFacts;
use crate::transcript::ir::{ContentLine, MessageRole, RowSurface};
use crate::transcript::markdown::render_markdown_lines;

// region:    --- Types

/// User or assistant prose — raw markdown, projected at render width, plus the
/// footer facts the entry's producer holds.
///
/// The three footer slots carry exactly what their producer knows and nothing
/// else: no fallback fill, no invented value. A slot stays `None` where the fact
/// is unknown or was never recorded (a `0` stamp, an empty or whitespace
/// identity is unknown), so an entry whose three slots are `None` renders
/// footerless.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEntry {
    pub role: MessageRole,
    pub markdown: String,
    /// When the entry was made, in Unix milliseconds. `i64`, the storage
    /// engine's own stamp type: no casts between the two.
    pub timestamp_millis: Option<i64>,
    /// The model identity the entry was produced with, as recorded.
    pub model: Option<String>,
    /// The agent identity the entry was produced with, as recorded.
    pub agent: Option<String>,
}

// endregion: --- Types

impl MessageEntry {
    /// Whether the entry has a footer fact to show. False only when its
    /// composition renders nothing: every slot is absent, holds an empty
    /// identity, or the stamp names no instant a calendar can spell. The entry
    /// then renders footerless.
    pub(crate) fn has_footer(&self) -> bool {
        FooterFacts::of_message(self).text().is_some()
    }

    /// This entry's rows at `canvas_width`: its markdown, projected.
    ///
    /// A user turn's rows carry the user surface, so every surface paints the
    /// block the pane paints — the A2A completion rows drawn on the user lane
    /// are user turns and take it too. Assistant prose is untinted and names no
    /// surface.
    pub fn lines(&self, canvas_width: Option<u16>) -> Vec<ContentLine> {
        let lines = render_markdown_lines(&self.markdown, canvas_width);
        match self.role {
            MessageRole::User => lines
                .into_iter()
                .map(|line| line.with_surface(RowSurface::User))
                .collect(),
            MessageRole::Assistant => lines,
        }
    }
}
