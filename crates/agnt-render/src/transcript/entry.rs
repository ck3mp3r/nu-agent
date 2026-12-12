//! Generic transcript entries: the store's data model.
//!
//! One entry per fact. A tool call is ONE [`ToolEntry`] for its whole life —
//! the entry carries the permission-gate `preview` and the completion
//! `result` in place, so no companion block is pushed.

use super::ir::{Display, MessageRole, NoticeKind};
use super::renderer::ItemStatus;
use agnt_kernel::ToolCall;
use agnt_kernel::builtin::{BuiltinKind, ToolKind};

// region:    --- Types

/// One tool call: identity, typed payload, and the displays it acquires over
/// its life.
///
/// The entry carries no classification of its own: what the call is, and how it
/// draws, is derived from the call on use ([`agnt_kernel::ToolCall::kind`]), the
/// same way the call line and the card are. A stored copy could drift from the
/// name it was classified from.
///
/// The timing slot is the producer's fact, never a render: how long the call
/// took, set when the completion record lands. Nothing derives a reading while
/// the call runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEntry {
    pub call: ToolCall,
    /// The permission-gate display, set in place while the call waits for a
    /// decision.
    pub preview: Option<Display>,
    /// The completion display, set in place when the call finishes.
    pub result: Option<Display>,
    pub status: ItemStatus,
    /// How long the call took, as the producer measured it. `None` while the call
    /// runs, and on a replayed session.
    pub elapsed_millis: Option<u64>,
}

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

/// A compaction or system notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeEntry {
    pub kind: NoticeKind,
    pub text: String,
}

/// One background task's call line: the task, the subject it works on, and the
/// status its glyph carries.
///
/// One entry for the task's whole life, like [`ToolEntry`]: the line is pushed
/// once, and finishing mutates its `status` in place. What the task produces —
/// a compaction's streamed summary — renders below the line as its own entries,
/// so the call line itself is stable except for its glyph.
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

/// Centered banner text (e.g. startup ASCII art).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerEntry {
    pub text: String,
}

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

impl ToolEntry {
    /// The display the entry renders, if it has one: the completion result
    /// takes over at completion; the preview shows while the call is pending
    /// and persists when the completion carries no display.
    pub fn display(&self) -> Option<&Display> {
        self.result.as_ref().or(self.preview.as_ref())
    }

    /// Blank rows this entry carries above and below its content.
    ///
    /// A gate preview that renders a code or diff surface is a banded region:
    /// it closes with one blank row, so the next tool call reads apart from it
    /// exactly as the pre-wave block boundary spaced it. A completion display
    /// closes with a row only when it carries a diff body, whose rows sit in
    /// the same band its preview painted; a completion body with no diff
    /// carries none. Every other entry is flush.
    pub fn padding(&self) -> (usize, usize) {
        let bottom = match (&self.result, &self.preview) {
            (None, Some(preview)) => usize::from(preview.bands()),
            (Some(result), _) => usize::from(result.has_diff()),
            (None, None) => 0,
        };
        (0, bottom)
    }
}

impl ReasoningEntry {
    /// The text a settled line shows after the name: the call's elapsed thinking
    /// time, or the withheld placeholder for a redacted block.
    ///
    /// The elapsed measure is the producer's; formatting it is the drawer's. A
    /// rail that measured nothing — still streaming, or replayed from a store
    /// that keeps no timing — carries no summary at all, so the line is the name
    /// alone.
    pub fn summary(&self) -> String {
        if self.thinking.is_none() && self.redacted {
            return "thinking withheld".to_string();
        }
        self.elapsed_millis
            .map(ToolEntry::format_elapsed)
            .unwrap_or_default()
    }
}

impl MessageEntry {
    /// Whether the entry has any footer fact to show. False only when all three
    /// slots are absent: the entry then renders footerless.
    pub fn has_footer(&self) -> bool {
        self.timestamp_millis.is_some() || self.model.is_some() || self.agent.is_some()
    }
}

/// One transcript entry. The store holds these; the render layer consumes
/// them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptEntry {
    Message(MessageEntry),
    Tool(ToolEntry),
    Task(TaskEntry),
    Reasoning(ReasoningEntry),
    Notice(NoticeEntry),
    Banner(BannerEntry),
}

impl TranscriptEntry {
    /// Blank rows this entry carries above and below its content, as
    /// `(top, bottom)`. Prose, notices, and banners are flush: the planner's
    /// pair table already carries their spacing. A tool entry adds the blank
    /// row its own display needs. The planner subtracts the adjacent paddings
    /// from the pair gap and adds the realized rows to the entry's rect, so the
    /// entry itself owns the blank rows around its content.
    pub fn padding(&self) -> (usize, usize) {
        match self {
            Self::Tool(tool) => tool.padding(),
            Self::Message(_)
            | Self::Task(_)
            | Self::Reasoning(_)
            | Self::Notice(_)
            | Self::Banner(_) => (0, 0),
        }
    }
}

// endregion: --- Types

// region:    --- Support

impl ToolEntry {
    /// The `nu` rail's summary: the time the command took, or the bound it was
    /// given.
    ///
    /// The elapsed is a settle-time fact: a call that carries a measure prints it
    /// alone, and one that carries none — the call still running, or a replayed
    /// session, which keeps no timing — prints the bound it was given. Nothing is
    /// derived while the call runs.
    ///
    /// `None` when the entry is not a `nu` call that names a command: that rail
    /// has no timing line to draw, so its row keeps the drawer's own summary.
    pub fn nu_summary(&self) -> Option<String> {
        if self.call.kind() != ToolKind::Builtin(BuiltinKind::Nu) {
            return None;
        }
        let bound = crate::call_line::nu_bound(&self.call.arguments)?;
        Some(match self.elapsed_millis {
            Some(elapsed) => format!("⏱ {}", Self::format_elapsed(elapsed)),
            None => format!("⏱ {bound}s"),
        })
    }

    /// One elapsed measure as the rail shows it: milliseconds under a second,
    /// tenths of a second under a minute, then whole minutes and seconds.
    ///
    /// The unit is chosen by magnitude, never by a caller's hint: a reader
    /// compares two rails by their numbers, so one spelling per magnitude keeps
    /// that comparison honest. The measure's owner formats it; no free function
    /// spells a rail's time.
    pub(crate) fn format_elapsed(millis: u64) -> String {
        if millis < 1_000 {
            return format!("{millis}ms");
        }
        if millis < 60_000 {
            return format!("{}.{:01}s", millis / 1_000, (millis % 1_000) / 100);
        }
        let seconds = millis / 1_000;
        format!("{}m{:02}s", seconds / 60, seconds % 60)
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/transcript/entry.rs"]
mod entry_test;

// endregion: --- Tests
