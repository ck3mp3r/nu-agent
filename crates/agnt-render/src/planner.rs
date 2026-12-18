//! The pure layout planner: the manager's items + a row context → [`FramePlan`].
//!
//! One walk over the item list answers the frame's whole geometry. Every entry
//! contributes the rows its family shapes, and every boundary contributes the
//! spacer rows the manager's rules owe between two neighbours or after the last
//! one — so a plan's row count is the length of the vectors it paints, and
//! nothing measures a block twice.
//!
//! The two callers of this walk differ in where an entry block's rows come from and
//! nowhere else: [`LayoutPlanner::plan`] shapes them from the items, while
//! [`LayoutPlanner::plan_heights`] takes the count a surface's measure memo already
//! answered. Both borrow the frame's geometry from this one walk.

use crate::backend::{RowRect, TranscriptBackend};
use crate::theme::Theme;
use crate::transcript::entry::TranscriptEntry;
use crate::transcript::ir::{Display, MessageRole};
use crate::transcript::manager::TranscriptManager;
use crate::transcript::render::{FamilyRender, RowContext, RowIR};
use crate::transcript::spacer::Spacer;

// region:    --- Types

/// The family the gap rules classify an entry into. It is the render layer's
/// own vocabulary: the planner derives it from the entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryFamily {
    User,
    Assistant,
    /// A bare tool call: one row and no band of its own.
    Tool,
    /// A tool card whose display bands: the call row, the band's own open and
    /// close rows, and the body between them.
    ToolCard,
    Task,
    Reasoning,
    Notice,
    Banner,
}

impl EntryFamily {
    /// Classify an entry. A tool call is one entry for its whole life, and a
    /// task line one `Task` entry, so this reads the entry variant and, for
    /// prose, the message role. A thinking rail is its own family: it spaces
    /// against its neighbours as part of the call's block, not as a turn.
    ///
    /// A tool entry splits on the display's own band signal: a display that
    /// bands paints a card, and the rules owe a gap after it, while a call with
    /// no banding content is the bare `Tool`.
    pub fn of(entry: &TranscriptEntry) -> Self {
        match entry {
            TranscriptEntry::Message(message) => match message.role {
                MessageRole::User => Self::User,
                MessageRole::Assistant => Self::Assistant,
            },
            TranscriptEntry::Tool(tool) => {
                if tool.display().is_some_and(Display::bands) {
                    Self::ToolCard
                } else {
                    Self::Tool
                }
            }
            TranscriptEntry::Task(_) => Self::Task,
            TranscriptEntry::Reasoning(_) => Self::Reasoning,
            TranscriptEntry::Notice(_) => Self::Notice,
            TranscriptEntry::Banner(_) => Self::Banner,
        }
    }
}

/// One block of a planned frame: the rows it was measured with, painted at the
/// rect those rows occupy.
///
/// The rows are the block's own — an entry's family row stream, a boundary's
/// spacer rows — so a plan's row count is the length of the vector it paints.
/// Nothing measures a block a second time, and no margin row is added to the
/// rect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedItem {
    /// The manager item this block belongs to: an entry's own index, or — for a
    /// boundary block — the index of the entry the rules owe those spacers
    /// after.
    pub index: usize,
    /// The family of the entry this block draws, or `None` for a boundary block.
    /// A block that names a family is the entry's own; the boundary blocks that
    /// follow it name the same index and carry none.
    pub entry: Option<EntryFamily>,
    /// The block's rows, in paint order.
    ///
    /// A plan built from a surface's measure memo carries no rows for an entry
    /// block: the surface answered that block's count from its own cache, and the
    /// same cache paints it. A boundary block always carries its spacer row.
    pub rows: Vec<RowIR>,
    /// Where those rows land, in absolute frame rows.
    pub rect: RowRect,
}

/// The frame the planner decides: every block of the frame in paint order, and
/// the frame's total height.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FramePlan {
    pub items: Vec<PlannedItem>,
    pub total_rows: usize,
}

/// The pure planner. Same items, same width, same row context → the same plan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LayoutPlanner;

// endregion: --- Types

// region:    --- LayoutPlanner

impl LayoutPlanner {
    /// Plan the manager's items under `ctx`: one block per item, and one block
    /// per spacer the manager's rules owe between two neighbours or after the
    /// last one.
    ///
    /// Every block carries the rows it was measured with — an entry its family
    /// row stream, a boundary its spacers' rows — so the frame's height is the
    /// sum of the vectors it paints and nothing measures a block twice. The frame
    /// always walks the whole item list: a slice head would lose the predecessor
    /// a pair's spacers are read from, and the rules never subtract a component's
    /// own margin from those rows.
    pub fn plan(manager: &TranscriptManager, ctx: &RowContext) -> FramePlan {
        let width = ctx.width.max(1);
        let ctx = RowContext::new(width, ctx.expanded, ctx.now_millis);
        walk(manager.entries(), width, |_, entry| {
            let rows = entry.rows(&ctx);
            let count = rows.len();
            (rows, count)
        })
    }

    /// Plan the entries at the row counts the caller already holds.
    ///
    /// The same one walk, with a surface's measure memo standing in for a
    /// projection: an entry block carries the count the caller accounted for and
    /// no rows of its own, while every boundary block carries its spacer row. The
    /// plan is still the frame's only geometry — its rects, its spacer rows and
    /// its `total_rows` are its own — so a memo that answered a count the entry
    /// does not project cannot move a rect without the plan moving with it.
    ///
    /// A consumer that paints entries from its own rendered-row cache plans this
    /// way; one that holds the rows plans through [`Self::plan`].
    pub fn plan_heights(
        entries: &[TranscriptEntry],
        width: usize,
        heights: impl Fn(usize) -> usize,
    ) -> FramePlan {
        walk(entries.iter(), width, |index, _| {
            (Vec::new(), heights(index))
        })
    }
}

// endregion: --- LayoutPlanner

// region:    --- FramePlan

impl FramePlan {
    /// Paint every block through `backend`, in frame order.
    ///
    /// One walk over the plan's items: the rows were shaped when the frame was
    /// planned, so paint only encodes them. Dispatch is static — the backend is a
    /// generic parameter, never a trait object.
    pub fn paint<B: TranscriptBackend>(&self, backend: &mut B, theme: &Theme) {
        for item in &self.items {
            backend.paint_item(item, theme);
        }
    }

    /// The entry's own block: the block that names `index` and draws a family.
    ///
    /// A boundary block names the entry the rules owe it after and carries no
    /// family, and it follows that entry's block, so the entry's own block is the
    /// only one that matches both.
    pub fn entry(&self, index: usize) -> Option<&PlannedItem> {
        self.items
            .iter()
            .find(|item| item.entry.is_some() && item.index == index)
    }
}

// endregion: --- FramePlan

// region:    --- Support

/// The plan's one walk: every entry contributes its block, and the manager's
/// rules contribute the spacers owed between each pair and after the last entry.
///
/// `block` answers one entry's rows and the row count its block spans — the same
/// number twice for a plan that carries its rows, and the surface's memo's count
/// for one that does not. The rows the rules owe are placed by [`push_spacers`],
/// so a spacer is made in exactly one place.
fn walk<'a>(
    entries: impl Iterator<Item = &'a TranscriptEntry>,
    width: usize,
    mut block: impl FnMut(usize, &TranscriptEntry) -> (Vec<RowIR>, usize),
) -> FramePlan {
    let width = width.max(1);
    let mut items = Vec::new();
    let mut row = 0;
    let mut above: Option<(usize, EntryFamily)> = None;

    for (index, entry) in entries.enumerate() {
        let family = EntryFamily::of(entry);
        if let Some((above_index, above_family)) = above {
            let spacers = TranscriptManager::between(above_family, family);
            push_spacers(&mut items, &mut row, above_index, width, spacers);
        }
        let (rows, count) = block(index, entry);
        items.push(PlannedItem {
            index,
            entry: Some(family),
            rows,
            rect: RowRect::new(row, width, count),
        });
        row += count;
        above = Some((index, family));
    }

    if let Some((last_index, last_family)) = above {
        let spacers = TranscriptManager::trailing(last_family);
        push_spacers(&mut items, &mut row, last_index, width, spacers);
    }

    FramePlan {
        items,
        total_rows: row,
    }
}

/// One planned block per spacer, at the running frame row, owned by the entry the
/// rules owe them after.
fn push_spacers(
    items: &mut Vec<PlannedItem>,
    row: &mut usize,
    index: usize,
    width: usize,
    spacers: Vec<Spacer>,
) {
    for spacer in spacers {
        items.push(PlannedItem {
            index,
            entry: None,
            rows: vec![spacer.row()],
            rect: RowRect::new(*row, width, 1),
        });
        *row += 1;
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../test/planner.rs"]
mod planner_test;

#[cfg(test)]
#[path = "../test/parity.rs"]
mod parity_test;

#[cfg(test)]
#[path = "../test/frame.rs"]
mod frame_test;

// endregion: --- Tests
