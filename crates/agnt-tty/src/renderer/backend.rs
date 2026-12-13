//! The ANSI backend: the render layer's terminal backend over the entry model.
//!
//! The TTY's own character is the row decoration: a family prefix (`[user] `,
//! `[tool] `, `[compaction] `, `[system] `) and the tool status indicator, with
//! ANSI styling gated by `use_color`. The content itself is the data level's
//! projection — the same functions the plain backend consumes — so both
//! backends carry the same rows and differ only in decoration. The
//! cross-backend golden test pins that agreement.

use agnt_kernel::{ToolCall, ToolStatus};
use agnt_render::tool_view::ToolView;
use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::ir::{ContentLine, MessageRole, NoticeKind, Span, StyleHint};
use agnt_render::transcript::markdown::{render_markdown_lines, rendered_line_to_plain_text};
use agnt_render::transcript::renderer::ItemStatus;
use agnt_render::{RenderBackend, RowRect, Theme};

use crate::ansi::{styled_rows, wrap_line};

// region:    --- Types

/// The ANSI backend's output: one decorated row per visual row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TtyBackend {
    lines: Vec<String>,
    use_color: bool,
    now_millis: u128,
}

// endregion: --- Types

// region:    --- Constructors

impl TtyBackend {
    /// A backend that emits ANSI escapes only when `use_color` is true.
    pub fn new(use_color: bool) -> Self {
        Self {
            lines: Vec::new(),
            use_color,
            now_millis: 0,
        }
    }

    /// Set the clock reading the status indicator animates at.
    pub fn with_now_millis(mut self, now_millis: u128) -> Self {
        self.now_millis = now_millis;
        self
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl TtyBackend {
    /// Number of rows written so far.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Take the painted rows out of the backend.
    ///
    /// A frame is painted in one pass and read once, so the rows leave with the
    /// backend that painted them: no caller needs a second copy while it lives.
    pub(crate) fn into_rows(self) -> Vec<String> {
        self.lines
    }
}

// endregion: --- Accessors

// region:    --- RenderBackend

impl RenderBackend for TtyBackend {
    fn render(&mut self, entry: &TranscriptEntry, rect: RowRect, theme: &Theme) {
        if self.lines.len() < rect.row {
            self.lines.resize(rect.row, String::new());
        }
        let content = self.entry_rows(entry, rect.width, theme);
        let lead = rect.content_offset.min(rect.rows);
        let mut rows = vec![String::new(); lead];
        rows.extend(content.into_iter().take(rect.rows.saturating_sub(lead)));
        rows.resize(rect.rows, String::new());
        self.lines.extend(rows);
    }

    fn measure(&self, entry: &TranscriptEntry, width: usize) -> usize {
        content_row_count(entry, width)
    }
}

// endregion: --- RenderBackend

// region:    --- Support

/// The label this backend gives a reasoning rail row. Display vocabulary lives
/// in the backend that draws it.
const REASONING_NAME: &str = "Thinking";

/// The family prefix a user message carries: the entry model's decoration, and
/// the shape the standing log's prompt row copies.
pub(crate) const USER_PREFIX: &str = "[user] ";

/// The family prefix the standing log attributes a streamed answer with. The
/// entry model spells the assistant family by carrying no prefix at all; a live
/// block has no entry around it to say whose answer it is, so the surface names
/// the family it is painting.
pub(crate) const ASSISTANT_PREFIX: &str = "[assistant] ";

impl TtyBackend {
    /// One entry's decorated content rows at `width`. Only the entry's first
    /// content row carries the family prefix and, for a tool, the status
    /// indicator; a wrapped continuation row carries its content alone. The
    /// entry's padding rows are the rect's: `render` emits them as blank rows
    /// above and below these, so both backends carry the same blanks.
    fn entry_rows(&self, entry: &TranscriptEntry, width: usize, theme: &Theme) -> Vec<String> {
        let width = width.max(1);
        let head = self.head(entry);
        let mut rows = Vec::new();
        for (line_index, line) in content_lines(entry, width).iter().enumerate() {
            for (row_index, row) in styled_rows(line, width, self.use_color, theme)
                .into_iter()
                .enumerate()
            {
                if line_index == 0 && row_index == 0 {
                    rows.push(format!("{head}{row}"));
                } else {
                    rows.push(row);
                }
            }
        }
        rows
    }

    /// The row-0 decoration for one entry: the family prefix plus, for a tool,
    /// the status indicator and the space that separates it from the call
    /// line. Families with no prefix return an empty string.
    fn head(&self, entry: &TranscriptEntry) -> String {
        match entry {
            TranscriptEntry::Message(message) => match message.role {
                MessageRole::User => USER_PREFIX.to_string(),
                MessageRole::Assistant => String::new(),
            },
            TranscriptEntry::Tool(tool) => tool_head(tool.status, self.now_millis),
            TranscriptEntry::Task(task) => {
                let indicator = task.status.indicator_char(self.now_millis);
                format!("[compaction] {indicator} ")
            }
            TranscriptEntry::Notice(notice) => match notice.kind {
                // A notice row is a system line, and the plain backend paints it
                // under the system family prefix.
                NoticeKind::System => "[system] ".to_string(),
            },
            // The stream renders no reasoning rail: reasoning records fold
            // silently, so this arm exists for completeness only and adds no
            // invented prefix.
            TranscriptEntry::Reasoning(_) => String::new(),
            TranscriptEntry::Banner(_) => String::new(),
        }
    }
}

/// The entry's content lines at `width`. Each family projects from its own
/// data; the tool entry renders its call line and its unified display,
/// `result.or(preview)`, no more. This mirrors the plain backend's projection
/// line for line: the backends share the data, not a helper layer.
fn content_lines(entry: &TranscriptEntry, width: usize) -> Vec<ContentLine> {
    match entry {
        TranscriptEntry::Message(message) => {
            let canvas_width = u16::try_from(width).unwrap_or(u16::MAX);
            render_markdown_lines(&message.markdown, Some(canvas_width))
        }
        TranscriptEntry::Tool(tool) => {
            let mut lines = vec![tool_call_row(&tool.call, tool.display().is_some())];
            if let Some(display) = tool.display() {
                lines.extend(display.project_lines());
            }
            lines
        }
        TranscriptEntry::Task(task) => vec![ContentLine::from_spans(vec![
            Span::new(task.name.clone(), StyleHint::Emphasis),
            Span::new(format!(" · {}", task.summary), StyleHint::Muted),
        ])],
        TranscriptEntry::Reasoning(reasoning) => vec![reasoning_row(reasoning)],
        TranscriptEntry::Notice(notice) => text_lines(&notice.text),
        TranscriptEntry::Banner(banner) => text_lines(&banner.text),
    }
}

// region:    --- Live rows

/// The `[tool] ` family prefix and the status glyph this surface draws, for a
/// live record that carries no entry of its own. `now_millis` is the clock
/// reading the running glyph animates at.
pub(crate) fn tool_head(status: ItemStatus, now_millis: u128) -> String {
    format!("[tool] {} ", status.indicator_char(now_millis))
}

/// The glyph status a settled call's disposition names: the shared indicator
/// vocabulary, so a live row and an entry-model row draw the same glyph.
pub(crate) fn tool_status(status: ToolStatus) -> ItemStatus {
    match status {
        ToolStatus::Success => ItemStatus::Done,
        ToolStatus::Failed => ItemStatus::Failed,
        ToolStatus::Cancelled => ItemStatus::Cancelled,
    }
}

/// The call row a tool draws: the identity rail when the content under it takes
/// the rail's place, else the tool's own name and its own call line. Every
/// surface that names a call reads this, so a live row and a replay agree.
pub(crate) fn tool_call_row(call: &ToolCall, carries_content: bool) -> ContentLine {
    let name = call.name.0.as_str();
    let call_line = call.call_line();
    let summary = call_line.as_str();
    let mut spans = Vec::new();
    if name.is_empty() {
        spans.push(Span::new(summary.to_string(), StyleHint::Muted));
    } else if let Some(identity) = call.identity_rail(carries_content) {
        // The content under the rail carries what the arguments summary would
        // have said, so the rail is the identity alone.
        spans.push(Span::new(identity, StyleHint::Emphasis));
    } else {
        spans.push(Span::new(name.to_string(), StyleHint::Emphasis));
        spans.push(Span::new(format!(" {summary}"), StyleHint::Muted));
    }
    ContentLine::from_spans(spans)
}

/// The reasoning rail's one-liner: the rail's name, and the elapsed measure or
/// the withheld placeholder when the entry carries one. A rail that measured
/// nothing shows the name alone.
pub(crate) fn reasoning_row(reasoning: &ReasoningEntry) -> ContentLine {
    let summary = reasoning.summary();
    let mut spans = vec![Span::new(REASONING_NAME.to_string(), StyleHint::Emphasis)];
    if !summary.is_empty() {
        spans.push(Span::new(format!(" · {summary}"), StyleHint::Muted));
    }
    ContentLine::from_spans(spans)
}

// endregion: --- Live rows

/// One content line per source line; an empty text still yields one row.
fn text_lines(text: &str) -> Vec<ContentLine> {
    if text.is_empty() {
        return vec![ContentLine::empty()];
    }
    text.lines()
        .map(|line| ContentLine::single(line.to_string(), StyleHint::Normal))
        .collect()
}

/// The number of rows `entry` occupies at `width`. The count is the wrapping's:
/// styling never adds or drops a row, so a measuring backend needs no theme.
fn content_row_count(entry: &TranscriptEntry, width: usize) -> usize {
    let width = width.max(1);
    content_lines(entry, width)
        .iter()
        .map(|line| wrap_line(&rendered_line_to_plain_text(line), width).len())
        .sum()
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/renderer/backend.rs"]
mod backend_test;

#[cfg(test)]
#[path = "../../test/renderer/golden.rs"]
mod golden_test;

#[cfg(test)]
#[path = "../../test/renderer/parity.rs"]
mod parity_test;

#[cfg(test)]
#[path = "../../test/renderer/support.rs"]
mod support;

// endregion: --- Tests
