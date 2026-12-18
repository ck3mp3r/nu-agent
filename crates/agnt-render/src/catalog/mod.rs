//! The lane vocabulary every backend resolves onto its own styles.
//!
//! The contract carries data only: a lane, its gutter glyphs, the columns it
//! reserves, and the wrap budgets those columns leave. A backend resolves each
//! datum onto its own palette, so the backends cannot drift on structure.

use crate::transcript::entry::TranscriptEntry;
use crate::transcript::ir::{MessageRole, NoticeKind, StyleHint};

// region:    --- Modules

pub mod panel;
pub mod picker;
mod row_head;
mod sectioned;
mod session_day;

pub use row_head::RowHead;
pub use sectioned::{SectionRow, SectionedRows, section_head_count, sectioned};
pub use session_day::SessionDay;

// endregion: --- Modules

// region:    --- Types

/// The lane a transcript entry renders in: the gutter glyphs and the columns
/// they reserve ahead of the entry's content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneKind {
    User,
    Tool,
    Compaction,
    System,
    Assistant,
    Banner,
    Reasoning,
}

impl LaneKind {
    /// Columns the cursor slot takes ahead of the marker on row 0.
    pub const CURSOR_SLOT_WIDTH: usize = 2;

    /// The lane of an entry.
    pub fn of_entry(entry: &TranscriptEntry) -> Self {
        match entry {
            TranscriptEntry::Message(message) => Self::of_message(message.role),
            TranscriptEntry::Tool(_) => Self::Tool,
            TranscriptEntry::Task(_) => Self::Compaction,
            TranscriptEntry::Reasoning(_) => Self::Reasoning,
            TranscriptEntry::Notice(notice) => Self::of_notice(notice.kind),
            TranscriptEntry::Banner(_) => Self::Banner,
        }
    }

    /// The lane of a prose entry, from the role its record carries.
    pub(crate) fn of_message(role: MessageRole) -> Self {
        match role {
            MessageRole::User => Self::User,
            MessageRole::Assistant => Self::Assistant,
        }
    }

    /// The lane a notice renders on, from the kind its record carries.
    pub(crate) fn of_notice(kind: NoticeKind) -> Self {
        match kind {
            // A notice row is a system line: the lane is the system notice lane,
            // and a footer warning never reaches here — it is status-line state.
            NoticeKind::System => Self::System,
        }
    }

    /// The hint the lane's gutter marker wears: the lane's own accent, dimmed so
    /// the rail is chrome in the lane's color, and no surface decides a lane's
    /// color — or its dim — for itself.
    pub(crate) fn marker_hint(self) -> StyleHint {
        match self {
            Self::User => StyleHint::MarkerUser,
            Self::Tool => StyleHint::MarkerTool,
            Self::System => StyleHint::MarkerNotice,
            Self::Banner => StyleHint::MarkerBanner,
            Self::Compaction | Self::Assistant | Self::Reasoning => StyleHint::MarkerMuted,
        }
    }

    /// The hint a continuation row's marker wears: the user rail keeps its glyph
    /// on every row, so it keeps the lane's accent; every other lane blanks the
    /// slot, and a blank cell has no ink to name.
    pub(crate) fn continuation_marker_hint(self) -> StyleHint {
        match self {
            Self::User => self.marker_hint(),
            Self::Tool
            | Self::Compaction
            | Self::Assistant
            | Self::Reasoning
            | Self::System
            | Self::Banner => StyleHint::Normal,
        }
    }

    /// Whether a row of this lane draws a status indicator after the marker.
    pub(crate) fn shows_status(self) -> bool {
        matches!(self, Self::Tool | Self::Compaction | Self::Reasoning)
    }

    /// The row-0 marker slot, two columns wide.
    pub fn marker(self) -> &'static str {
        match self {
            Self::User => "╎ ",
            Self::Tool => "⚙ ",
            Self::Compaction => "≡ ",
            Self::Reasoning => "✻ ",
            Self::System => "· ",
            Self::Assistant | Self::Banner => "  ",
        }
    }

    /// The continuation-row marker slot. The user rail keeps its glyph on
    /// every row so a multi-row turn holds a constant gutter; every other lane
    /// blanks the slot.
    pub fn continuation_marker(self) -> &'static str {
        match self {
            Self::User => "╎ ",
            Self::Assistant | Self::Banner => "  ",
            Self::Tool | Self::Compaction | Self::Reasoning | Self::System => "  ",
        }
    }

    /// Whether rows reserve a cursor slot ahead of the marker. The tool,
    /// notice, and banner lanes do; the user rail and prose lanes do not.
    pub fn cursor_slot(self) -> bool {
        match self {
            Self::User | Self::Assistant => false,
            Self::Tool | Self::Compaction | Self::Reasoning | Self::System | Self::Banner => true,
        }
    }

    /// Columns the lane reserves before the entry's content.
    pub fn prefix_width(self) -> usize {
        let slot = if self.cursor_slot() {
            Self::CURSOR_SLOT_WIDTH
        } else {
            0
        };
        self.marker().chars().count() + slot
    }

    /// The wrap budget for a row of this lane at `width`: the pane width less
    /// the lane's head, the right margin, and the status indicator's columns
    /// when a row of this lane draws one.
    pub(crate) fn content_budget(self, width: usize) -> usize {
        content_wrap_width(width, self.shows_status(), self.prefix_width())
    }

    /// The wrap budget for a row of this lane that draws no status indicator:
    /// the display body a call line opens onto. It is the lane's head and the
    /// right margin alone, because no indicator ever stands on those rows.
    pub(crate) fn body_budget(self, width: usize) -> usize {
        content_wrap_width(width, false, self.prefix_width())
    }
}

/// The columns kept clear at every row's right edge, so no row's text reaches
/// the last two columns.
const RIGHT_MARGIN: usize = 2;

/// The columns a status indicator and the space after it spend.
const STATUS_INDICATOR_WIDTH: usize = 2;

/// The columns the cursor slot shows when it marks the row.
const CURSOR_MARK: &str = "> ";

/// The columns the cursor slot shows when it marks nothing.
const BLANK_SLOT: &str = "  ";

/// The wrap budget for content drawn after a lane head: the pane width less the
/// head's columns, the right margin, and the status indicator's columns when the
/// row draws one.
pub fn content_wrap_width(width: usize, has_status: bool, prefix_width: usize) -> usize {
    let indicator = if has_status {
        STATUS_INDICATOR_WIDTH
    } else {
        0
    };
    width
        .saturating_sub(prefix_width + RIGHT_MARGIN + indicator)
        .max(1)
}

/// One lane gutter line: the marker slot and, on the row the cursor marks, the
/// cursor slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneLine {
    pub kind: LaneKind,
    pub cursor: bool,
}

impl LaneLine {
    pub const fn new(kind: LaneKind) -> Self {
        Self {
            kind,
            cursor: false,
        }
    }

    /// Mark row 0 with the cursor slot.
    pub const fn with_cursor(self) -> Self {
        Self {
            kind: self.kind,
            cursor: true,
        }
    }

    /// Columns the line reserves before content.
    pub fn prefix_width(&self) -> usize {
        self.kind.prefix_width()
    }
}

impl LaneLine {
    /// This lane's row head. `glyph` is the status indicator the row draws, and
    /// a continuation row blanks it and takes the continuation marker.
    pub fn head(&self, glyph: Option<&'static str>, continuation: bool) -> RowHead {
        RowHead {
            indent: 0,
            slot: if self.kind.cursor_slot() {
                if self.cursor && !continuation {
                    CURSOR_MARK
                } else {
                    BLANK_SLOT
                }
            } else {
                ""
            },
            marker: if continuation {
                self.kind.continuation_marker()
            } else {
                self.kind.marker()
            },
            glyph: if continuation { None } else { glyph },
            marker_hint: if continuation {
                self.kind.continuation_marker_hint()
            } else {
                self.kind.marker_hint()
            },
            glyph_hint: None,
        }
    }

    /// This lane's row head with the row's content centered: the head shifts
    /// right so the head and `content_chars` together center in `width`.
    pub(crate) fn centered_head(
        &self,
        glyph: Option<&'static str>,
        continuation: bool,
        content_chars: usize,
        width: usize,
    ) -> RowHead {
        let head = self.head(glyph, continuation);
        let taken = head.gutter().chars().count() + head.leading().chars().count();
        RowHead {
            indent: width.saturating_sub(taken + content_chars) / 2,
            ..head
        }
    }
}

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/catalog/sectioned.rs"]
mod sectioned_test;

#[cfg(test)]
#[path = "../../test/catalog/session_day.rs"]
mod session_day_test;

#[cfg(test)]
#[path = "../../test/catalog.rs"]
mod catalog_test;

// endregion: --- Tests
