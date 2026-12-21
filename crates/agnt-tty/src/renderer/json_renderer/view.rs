//! The structured log's drawer: how this surface words the data it draws.
//!
//! A line is the surface's rendering of a record, never the record's own text:
//! the severity a settled call carries, the disposition word beside it, and how
//! many characters of a payload a summary carries are all this surface's choices.
//! They are one trait, implemented for the data type each is drawn from, so the
//! kernel datum carries its canonical spelling and no per-layer text mapping,
//! and no free function reads another type's fields to build a line of this
//! surface.
//!
//! The receiver is a concrete type at every call site, so the dispatch stays
//! static. This is the headless log's drawer and only that: the text surface's
//! rows are [`crate::view::TtyView`], and the two carry no method in common.

use agnt_kernel::{ToolStatus, Usage};

use super::{LogLevel, LogOutcome, LogTokens};

// region:    --- Types

/// How much of a payload a summary carries: the head a collector can index, and
/// never the whole body.
const SUMMARY_HEAD_CHARS: usize = 200;

/// The words, the severity and the bounded payload this surface draws for the
/// data it is handed.
///
/// Every implementer is a foreign type — the kernel's `ToolStatus` and `Usage`,
/// and `str` for a payload's head — so the trait is the orphan-legal seam, and
/// the concrete receiver keeps the dispatch static.
pub(crate) trait LogView {
    /// The severity this datum's line carries. A datum that names no severity of
    /// its own answers the neutral one.
    fn level(&self) -> LogLevel {
        LogLevel::Info
    }

    /// The disposition this datum names. A datum that names none answers `None`.
    fn outcome(&self) -> Option<LogOutcome> {
        None
    }

    /// The token totals as the schema carries them. A datum that carries no
    /// totals answers `None`.
    fn tokens(&self) -> Option<LogTokens> {
        None
    }

    /// The head of this payload, bounded by [`SUMMARY_HEAD_CHARS`]. A datum that
    /// is no payload answers an empty string, which no call site reads.
    fn summary_head(&self) -> String {
        String::new()
    }
}

// endregion: --- Types

// region:    --- LogView: Impls

impl LogView for ToolStatus {
    fn level(&self) -> LogLevel {
        match self {
            Self::Success => LogLevel::Info,
            Self::Failed => LogLevel::Error,
            Self::Cancelled => LogLevel::Warn,
        }
    }

    fn outcome(&self) -> Option<LogOutcome> {
        let outcome = match self {
            Self::Success => LogOutcome::Success,
            Self::Failed => LogOutcome::Failed,
            Self::Cancelled => LogOutcome::Cancelled,
        };
        Some(outcome)
    }
}

impl LogView for Usage {
    fn tokens(&self) -> Option<LogTokens> {
        let tokens = LogTokens {
            input: self.input_tokens,
            output: self.output_tokens,
            total: self.total_tokens,
            thinking: self.reasoning_tokens,
        };
        Some(tokens)
    }
}

impl LogView for str {
    fn summary_head(&self) -> String {
        self.chars().take(SUMMARY_HEAD_CHARS).collect()
    }
}

// endregion: --- LogView: Impls
