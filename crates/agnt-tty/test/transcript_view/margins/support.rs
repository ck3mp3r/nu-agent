//! The margin suite's shared fixtures: the master session, the frame and the
//! plan the goldens compare, and the footer row they spell for themselves.

use agnt_kernel::{PromptRecord, PromptStamps, SessionRecord};
use agnt_render::catalog::LaneKind;
use agnt_render::transcript::render::RowContext;
use agnt_render::{FramePlan, LayoutPlanner, PlannedItem, Theme};
use chrono::{DateTime, Local};

use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::TranscriptView;

use super::support::*;

pub(crate) const NARROW: usize = 40;
pub(crate) const WIDE: usize = 120;

/// The identities the master session's turns carry: short enough that the footer
/// composition fits the narrow frame's content budget as well as the wide one, so
/// one row vector serves both widths.
pub(crate) const AGENT: &str = "default";
pub(crate) const MODEL: &str = "gpt-5";

/// How the footer's stamp reads, spelled here as the entry spells it, so the
/// golden is the composition and not the machine's time zone.
const STAMP_FORMAT: &str = "%Y-%m-%d %H:%M";

/// The body a diff result carries: the banded surface the tool's own entry
/// reserves its closing row for.
pub(crate) const DIFF: &str = "--- a/src/render.rs\n+++ b/src/render.rs\n@@ -1 +1 @@\n-old\n+new\n";

pub(crate) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The master session: `user1 → reasoning → tool(banded) → tool(unbanded) →
/// assistant → user2`. It holds every pair the table names — the user block's two
/// rows, the rail's one, the card's own closing band row, the one bare row the
/// manager owes after a card, the reply's one, and the closing user turn's two —
/// with each user turn carrying its footer facts.
pub(crate) fn session() -> Vec<SessionRecord> {
    let call = inference();
    let edit = edit_call();
    let read = read_call();
    vec![
        session_prompt("user one"),
        inference_started(call),
        reasoning_chunk(call, "weighing the seams"),
        reasoning_settled(call, Some("the seams settled"), false, Some(1_200)),
        tool_started(&edit),
        tool_completed(&edit, succeeded(DIFF), Some(40)),
        tool_started(&read),
        tool_completed(&read, succeeded("the plan holds"), Some(12)),
        inference_chunk(call, "the reply"),
        session_prompt("user two"),
    ]
}

/// The same session with the reply last: no user turn closes it.
pub(crate) fn session_ending_on_the_reply() -> Vec<SessionRecord> {
    let mut records = session();
    records.pop();
    records
}

/// A prompt the master session opens a turn with: the suite's stamps, narrowed to
/// the identities the narrow frame spells in full.
fn session_prompt(text: &str) -> SessionRecord {
    SessionRecord::Prompt(PromptRecord {
        text: text.to_string(),
        stamps: PromptStamps {
            millis: stamps().millis,
            model: Some(MODEL.to_string()),
            agent: Some(AGENT.to_string()),
        },
        task_id: None,
    })
}

// endregion:    --- Fixtures

// region:    --- Rows

/// The frame the surface paints for `records` at `width`.
pub(crate) fn frame(
    records: &[SessionRecord],
    width: usize,
    use_color: bool,
    theme: &Theme,
) -> Vec<String> {
    let mut view = TranscriptView::new(std::io::sink(), width, use_color, policy(), *theme);
    for record in records {
        view.draw(RenderInput::Record(record));
    }
    view.rows()
}

/// The plan the same records fold into at `width`: the row accounting the drawn
/// frame must match.
pub(crate) fn plan(records: &[SessionRecord], width: usize) -> FramePlan {
    LayoutPlanner::plan(
        fold_records(records).manager(),
        &RowContext::new(width, false, 0),
    )
}

/// The entry's own block: the block that names its family and draws it.
pub(crate) fn entry_block(plan: &FramePlan, index: usize) -> Result<&PlannedItem> {
    plan.entry(index)
        .ok_or_else(|| format!("entry {index} is planned").into())
}

/// The boundary blocks the rules placed between the entry's own block and the
/// entry above it: the first row they occupy and how many there are.
pub(crate) fn gap_above(plan: &FramePlan, index: usize) -> (usize, usize) {
    let Some(position) = plan
        .items
        .iter()
        .position(|item| item.entry.is_some() && item.index == index)
    else {
        return (0, 0);
    };
    let start = plan.items[..position]
        .iter()
        .rposition(|item| item.entry.is_some())
        .map_or(0, |above| above + 1);
    (
        plan.items.get(start).map_or(0, |item| item.rect.row),
        position - start,
    )
}

/// The boundary blocks the rules placed after the last entry: the rows the frame
/// closes on.
pub(crate) fn trailing_gap(plan: &FramePlan) -> usize {
    plan.items
        .iter()
        .rposition(|item| item.entry.is_some())
        .map_or(0, |last| plan.items.len() - last - 1)
}

/// The footer row a stamped user turn closes on: the block's rail, then the
/// composition right-aligned in the lane's content budget.
///
/// The stamp is spelled here as the entry spells it, so the golden is the
/// composition and not the machine's time zone.
pub(crate) fn footer_row(agent: &str, model: &str, width: usize) -> Result<String> {
    let millis = stamps().millis.ok_or("the fixture carries a stamp")?;
    let stamp = DateTime::from_timestamp_millis(millis).ok_or("the fixture stamp is an instant")?;
    let footer = format!(
        "{agent} · {model} · {}",
        stamp.with_timezone(&Local).format(STAMP_FORMAT)
    );
    Ok(format!(
        "╎ {footer:>budget$}",
        budget =
            agnt_render::catalog::content_wrap_width(width, false, LaneKind::User.prefix_width())
    ))
}

// endregion:    --- Rows
