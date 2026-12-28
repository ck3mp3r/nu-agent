//! Every family's `rows` impl: the shape one entry's record paints, and the
//! entry enum's dispatch onto it.

use crate::catalog::{LaneKind, LaneLine};
use crate::transcript::entry::{
    BannerEntry, MessageEntry, NoticeEntry, ReasoningEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use crate::transcript::ir::{ContentLine, MessageRole};

use super::row::{FamilyRender, RowContext, RowIR};
use super::support::{
    body_rows, content_rows, footer_rows, head_with_glyph, surface_row, text_lines, user_margin_row,
};
use super::wrap::wrap_line;

// region:    --- Families

impl FamilyRender for MessageEntry {
    /// The turn's own margin, its prose rows, then the footer pair when the entry
    /// carries facts to close it with.
    ///
    /// A user turn's box is its own: the bled rail row above the prose and the one
    /// below the footer are rows of this block, so the block paints the same box
    /// wherever it stands in the list — head, interior, or alone.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let lane = LaneKind::of_message(self.role);
        let lane_line = LaneLine::new(lane);
        let budget = lane.content_budget(ctx.width);
        let canvas = u16::try_from(budget).unwrap_or(u16::MAX);
        let mut lines = self.lines(Some(canvas));
        if lines.is_empty() {
            lines.push(ContentLine::empty());
        }
        let mut rows = Vec::new();
        if self.role == MessageRole::User {
            rows.push(user_margin_row());
        }
        rows.extend(content_rows(lane, &lines, budget, |continuation| {
            lane_line.head(None, continuation)
        }));
        rows.extend(footer_rows(self, budget));
        if self.role == MessageRole::User {
            rows.push(user_margin_row());
        }
        rows
    }
}

impl FamilyRender for ToolEntry {
    /// The call rows — the name line, and the payload line a call with no body
    /// under its rail carries — then the display body it opens onto: a banded
    /// body opens and closes on a margin row of its own surface, and its rows
    /// sit between.
    ///
    /// The close is the card's, not the current display's: a card whose preview
    /// banded keeps its closing margin when the completion replaces the body with
    /// one that names no surface, so the handover costs no row.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let lane = LaneKind::Tool;
        let lane_line = LaneLine::new(lane);
        let status = Some(self.status);
        let mut rows = content_rows(
            lane,
            &self.call_rows(),
            lane.content_budget(ctx.width),
            |continuation| head_with_glyph(lane_line, status, ctx.now_millis, continuation),
        );
        let Some(display) = self.display() else {
            return rows;
        };
        let body = display.project_lines();
        if body.is_empty() {
            return rows;
        }
        let band = body.iter().find_map(|line| line.surface);
        if let Some(surface) = band {
            rows.push(surface_row(lane, surface));
        }
        rows.extend(body_rows(lane, lane_line, &body, ctx.width));
        if let Some(surface) = band.or_else(|| self.card_band()) {
            rows.push(surface_row(lane, surface));
        }
        rows
    }
}

impl FamilyRender for ReasoningEntry {
    /// The rail's one-liner, then — when the surface has it open — the full
    /// thinking text under it, in place.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let lane = LaneKind::Reasoning;
        let lane_line = LaneLine::new(lane);
        let status = Some(self.status);
        let mut rows = content_rows(
            lane,
            &[self.call_row()],
            lane.content_budget(ctx.width),
            |continuation| head_with_glyph(lane_line, status, ctx.now_millis, continuation),
        );
        rows.extend(content_rows(
            lane,
            &self.expansion(ctx.expanded),
            lane.body_budget(ctx.width),
            |_| lane_line.head(None, true),
        ));
        rows
    }
}

impl FamilyRender for TaskEntry {
    /// The task's call line: one row, however many it takes.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let lane = LaneKind::Compaction;
        let lane_line = LaneLine::new(lane);
        let status = Some(self.status);
        content_rows(
            lane,
            &[self.call_row()],
            lane.content_budget(ctx.width),
            |continuation| head_with_glyph(lane_line, status, ctx.now_millis, continuation),
        )
    }
}

impl FamilyRender for NoticeEntry {
    /// One row per source line on the notice lane, wrapped at the pane's budget.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let lane = LaneKind::of_notice(self.kind);
        let lane_line = LaneLine::new(lane);
        content_rows(
            lane,
            &text_lines(&self.text),
            lane.content_budget(ctx.width),
            |continuation| lane_line.head(None, continuation),
        )
    }
}

impl FamilyRender for BannerEntry {
    /// One row per source line, each shifted right so the head and its own words
    /// center in the pane together.
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        let lane = LaneKind::Banner;
        let lane_line = LaneLine::new(lane);
        let budget = lane.content_budget(ctx.width);
        let mut rows = Vec::new();
        for (line_index, line) in text_lines(&self.text).iter().enumerate() {
            for (row_index, spans) in wrap_line(line, budget).into_iter().enumerate() {
                let continuation = line_index > 0 || row_index > 0;
                let chars = spans.iter().map(|span| span.text.chars().count()).sum();
                rows.push(RowIR {
                    lane: Some(lane),
                    head: lane_line.centered_head(None, continuation, chars, ctx.width),
                    line: line.wrapped_row(spans),
                    wrapped: row_index > 0,
                });
            }
        }
        rows
    }
}

/// The entry enum's dispatch: every arm delegates to that family's own impl, so
/// a new family is one `rows` impl and one arm here, and both surfaces inherit
/// it.
impl FamilyRender for TranscriptEntry {
    fn rows(&self, ctx: &RowContext) -> Vec<RowIR> {
        match self {
            Self::Message(entry) => entry.rows(ctx),
            Self::Tool(entry) => entry.rows(ctx),
            Self::Task(entry) => entry.rows(ctx),
            Self::Reasoning(entry) => entry.rows(ctx),
            Self::Notice(entry) => entry.rows(ctx),
            Self::Banner(entry) => entry.rows(ctx),
        }
    }
}

// endregion: --- Families
