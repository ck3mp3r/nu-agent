//! The compaction vocabulary: where a sweep came from, which pass it streams,
//! and the pipeline it narrates.

// region:    --- Types

/// Where a compaction came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompactionSource {
    /// The conversation crossed the compaction threshold on its own.
    Auto,
    /// Something asked for the compaction explicitly.
    Manual,
}

/// Which pass of a split-turn compaction streamed a summary delta: the history
/// summary, or the earlier part of the turn the cut splits.
///
/// A split turn runs both passes into one block. The history pass is the larger,
/// primary text and the pass a surface paints; the turn-prefix pass is the
/// secondary one, whose text reaches the block through the merged summary the
/// completion carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryStage {
    /// The history summary: the region the sweep replaces.
    History,
    /// The earlier part of the turn the cut splits.
    TurnPrefix,
}

/// The compaction pipeline: the transcript-mutating sweep. A compaction that
/// runs brackets its summary stream (`Started` … chunks … `Completed`); one
/// that fails narrates `Failed` instead of `Completed`. The summary text is the
/// transcript content that replaced the swept region.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactionRecord {
    /// A compaction was decided for the session.
    Requested { source: CompactionSource },
    /// The compaction sweep started.
    Started { source: CompactionSource },
    /// One streamed delta of the compaction summary; `stage` names the pass it
    /// belongs to, and `aggregated` accumulates from that pass's start.
    SummaryChunk {
        source: CompactionSource,
        stage: SummaryStage,
        delta: String,
        aggregated: String,
    },
    /// The sweep finished; `summary` is the text that replaced the region.
    ///
    /// A live sweep names its source. A replayed completion carries `None`: the
    /// store persists the summary, not where the sweep came from.
    Completed {
        source: Option<CompactionSource>,
        summary: String,
    },
    /// The sweep failed; the region is untouched and `message` says why.
    Failed {
        source: CompactionSource,
        message: String,
    },
    /// The newest compaction was undone: the entries it replaced are back in
    /// the transcript.
    Uncompacted { source: CompactionSource },
}

// endregion: --- Types
