//! The surface policy: what a drawer paints, and how much of it.

// region:    --- Types

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verbosity {
    Quiet,
    Normal,
    Verbose,
    VeryVerbose,
    Trace,
}

/// The content tier a policy draws at: how much of a turn's signal a surface
/// carries.
///
/// The tier is the ladder itself, not a per-row decision: every emit site maps
/// to one rung, and a rung the policy does not reach draws no row at all. TUI and
/// TTY sit at [`Self::Bodies`] at every verbosity, so their landed row set is
/// unchanged; the headless log climbs from [`Self::Signals`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContentTier {
    /// The signals alone: boot, the turn open and its prompt rows, the assistant
    /// answer, task terminators, the turn-end row, permission refusals,
    /// compaction, and errors.
    Signals,
    /// Adds the tool call summaries — name and outcome, no payload — and the
    /// per-turn token total.
    Calls,
    /// Adds the full content: the result and diff bodies, and the pending
    /// preview card.
    Bodies,
}

/// The kind of log surface a drawer paints.
///
/// One surface streams a standing log of what peers ask this agent; the other
/// answers a single prompt. The two draw the same records and differ in the rows
/// a collector cannot use: the standing log folds a turn's cost into one row and
/// drops the rail's own timing line, because the turn's events already carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    /// The promptless standing log.
    Standing,
    /// One turn's paint: the surface a single prompt is answered on.
    SingleTurn,
}

impl SurfaceKind {
    /// Whether this is the standing log rather than one turn's paint.
    pub(crate) fn is_standing(self) -> bool {
        matches!(self, Self::Standing)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiPolicy {
    pub quiet: bool,
    pub verbosity: Verbosity,
    /// The content tier this surface draws at. The mode resolves it once, from the
    /// verbosity it was asked for, and every drawer reads it instead of deriving a
    /// gate of its own.
    pub tier: ContentTier,
}

// endregion: --- Types

// region:    --- ContentTier: Impls

impl ContentTier {
    /// Whether the tool call rows are drawn at all.
    pub(crate) fn shows_calls(self) -> bool {
        self >= Self::Calls
    }

    /// Whether the heavy content is drawn: the result and diff bodies, the
    /// result text under a settled row, and the pending preview card.
    pub(crate) fn shows_bodies(self) -> bool {
        self >= Self::Bodies
    }
}

// endregion: --- ContentTier: Impls

// region:    --- UiPolicy: Impls

impl UiPolicy {
    pub fn allows_spinner(self) -> bool {
        !self.quiet
    }

    /// Whether this policy draws the tool call rows: the tier's gate under the
    /// operator's full suppression.
    pub(crate) fn shows_tool_calls(self) -> bool {
        !self.quiet && self.tier.shows_calls()
    }

    /// Whether this policy draws the heavy content: the tier's gate under the
    /// operator's full suppression.
    pub(crate) fn shows_tool_bodies(self) -> bool {
        !self.quiet && self.tier.shows_bodies()
    }
}

// endregion: --- UiPolicy: Impls
