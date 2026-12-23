//! The row vocabulary a family shapes its stream with: the row, the context it
//! is shaped under, and the family trait that emits it.

use crate::catalog::{LaneKind, RowHead};
use crate::theme::{Color, Theme};
use crate::transcript::ir::ContentLine;

// region:    --- Types

/// One row of a family's stream: the head a surface reserves ahead of it and
/// the line it paints.
///
/// `lane` is the row's own lane, so an encoder resolves the lane's text ink
/// without re-deriving a lane from the head: two lanes share one marker ink, so
/// a head cannot name the lane it belongs to. A spacer between two entries
/// belongs to no lane, and names none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowIR {
    pub lane: Option<LaneKind>,
    pub head: RowHead,
    pub line: ContentLine,
    /// Whether this row is a soft-wrapped continuation of the row above it: the same
    /// content line, broken at the row's wrap budget. A row a source line or a block
    /// opens carries `false`, so the wrapper is the one place the break is decided.
    pub wrapped: bool,
}

impl RowIR {
    /// The slot this row's lane-inheriting spans take: the lane's own text ink,
    /// or the pane's body text for a row that names no lane.
    ///
    /// Both encoders ask this one question of a row, so the base a role inherits
    /// is decided once and the two surfaces cannot resolve a row's prose in
    /// different ink.
    pub fn base_ink(&self, theme: &Theme) -> Color {
        match self.lane {
            Some(LaneKind::Compaction) => theme.muted,
            Some(LaneKind::System) => theme.notice,
            Some(LaneKind::Banner) => theme.banner,
            Some(LaneKind::User | LaneKind::Tool | LaneKind::Assistant | LaneKind::Reasoning)
            | None => theme.text,
        }
    }
}

/// The context a family's rows are shaped under: the width they wrap to, the
/// surface's selection state for a rail the family draws, and the clock a status
/// glyph animates at.
///
/// Data only. A row's shape reads no theme and no colour decision — those are the
/// encoder's, resolved after the stream is walked — which is what lets a planner
/// shape a record before any surface has resolved a palette for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowContext {
    pub width: usize,
    pub expanded: bool,
    pub now_millis: u128,
}

impl RowContext {
    /// The context at `width`, with the surface's rail selection and clock.
    pub const fn new(width: usize, expanded: bool, now_millis: u128) -> Self {
        Self {
            width,
            expanded,
            now_millis,
        }
    }
}

/// One family's rows under a [`RowContext`].
///
/// A family's row COUNT is `rows(..).len()`: the planner measures through the
/// same call the surfaces paint, so a plan and its paint cannot disagree about
/// how many rows a record costs. The impls sit on the concrete entry types, so
/// the dispatch stays static.
pub trait FamilyRender {
    /// The family's rows under `ctx`, in order.
    ///
    /// `ctx.expanded` is the surface's selection state for a rail the family
    /// draws — the one fact a row set reads beyond the record.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR>;
}

// endregion: --- Types
