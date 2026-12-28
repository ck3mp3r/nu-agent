//! Generic transcript entries: the store's data model.
//!
//! One entry per fact. A tool call is ONE [`ToolEntry`] for its whole life —
//! the entry carries the permission-gate `preview` and the completion
//! `result` in place, so no companion block is pushed.

// region:    --- Modules

mod banner;
mod footer;
mod message;
mod reasoning;
mod task;
mod tool;

pub use banner::STARTUP_LOGOS;
pub use footer::FooterFacts;
pub use message::MessageEntry;
pub use reasoning::ReasoningEntry;
pub use task::TaskEntry;
pub use tool::ToolEntry;

use crate::transcript::ir::NoticeKind;

#[cfg(test)]
use footer::stamp_text;

// endregion: --- Modules

// region:    --- Types

/// A compaction or system notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeEntry {
    pub kind: NoticeKind,
    pub text: String,
}

/// Centered banner text (e.g. startup ASCII art).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannerEntry {
    pub text: String,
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

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/transcript/entry.rs"]
mod entry_test;

#[cfg(test)]
#[path = "../../../test/transcript/footer.rs"]
mod footer_test;

// endregion: --- Tests
