//! The transcript's list, and the rules that space it.
//!
//! One type owns both the ordered items and the spacers between them, so it is the
//! only place a neighbour is looked at: no component sees a neighbour, a family or
//! a count. Its state is the list and the fold cursor, and no more — the item above
//! an entry is read from the list, the rows a frame closes on are a query, and no
//! settle point is cached.
//!
//! A record lands as an item. The drawer claims the record's ordinal, then appends
//! what the record yielded; a spacer becomes an item when the frame that places one
//! is planned. The item vocabulary stays inside this crate, so a drawer reads and
//! updates the entries the list holds.

use crate::planner::EntryFamily;
use crate::transcript::entry::TranscriptEntry;
use crate::transcript::item::TranscriptItem;
use crate::transcript::spacer::Spacer;

// region:    --- Types

/// A transcript's items, in fold order, and how much of the record stream they
/// already hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranscriptManager {
    /// The ordered truth: an item's position is its index here, and nothing else
    /// carries a position.
    items: Vec<TranscriptItem>,
    /// The fold ordinal: the count of records the fold has consumed, and the
    /// idempotence key. It names a record, never an item position.
    applied: usize,
}

// endregion: --- Types

// region:    --- Fold

impl TranscriptManager {
    /// Claim the record at `ordinal`.
    ///
    /// `ordinal` is the count of records the drawer has consumed including this
    /// one. A record whose ordinal is at or below the one this list already holds is
    /// already folded, so claiming it answers `false` and the caller appends
    /// nothing: a replayed prefix costs no item. The manager re-numbers nothing — it
    /// records the ordinal it was handed and never derives one from an item
    /// position.
    pub fn apply(&mut self, ordinal: usize) -> bool {
        if ordinal <= self.applied {
            return false;
        }
        self.applied = ordinal;
        true
    }

    /// Append the entry the claimed record yielded, and answer its position.
    pub fn append(&mut self, entry: TranscriptEntry) -> usize {
        let index = self.items.len();
        self.items.push(TranscriptItem::Entry(entry));
        index
    }

    /// The fold ordinal: the count of records consumed.
    pub fn applied(&self) -> usize {
        self.applied
    }
}

// endregion: --- Fold

// region:    --- Accessors

impl TranscriptManager {
    /// The entries the list holds, in fold order.
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &TranscriptEntry> {
        self.items.iter().map(TranscriptItem::entry)
    }

    /// The entry the item at `index` holds.
    pub fn entry(&self, index: usize) -> Option<&TranscriptEntry> {
        self.items.get(index).map(TranscriptItem::entry)
    }

    /// The entry the item at `index` holds, for an in-place update.
    pub fn entry_mut(&mut self, index: usize) -> Option<&mut TranscriptEntry> {
        self.items.get_mut(index).map(TranscriptItem::entry_mut)
    }

    /// Drop every item from `len` on.
    pub fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
    }
}

// endregion: --- Accessors

// region:    --- Rules

impl TranscriptManager {
    /// The spacers between two neighbours, as the pair table states them.
    ///
    /// A spacer is a bare gap: a component's margin is its own rows, so the table
    /// never carries a row of a neighbour's box. The table is the pair spacing
    /// the components' own margins complement, and a spacer is emitted once per
    /// row it names:
    ///
    /// 1. a bare call opens onto a call flush, and a banded card closes with its
    ///    band edge, so it owes one bare row after it — whatever follows;
    /// 2. tool → assistant, and assistant → tool → one row;
    /// 3. a thinking rail on either side → one row: the rail is part of the call's
    ///    block, so it closes the block above and opens the one below with a single
    ///    blank row; and user → rail, and rail → user, → one row: the user block's
    ///    own bled row stands on that side, so the pair keeps its one blank row;
    /// 4. any → user → one row — except rail → user, which the block's own top bled
    ///    row closes;
    /// 5. user → any → one row — except user → user, where both blocks carry their
    ///    own margins and the pair needs no row between them;
    /// 6. every other pair → two rows, a closing row and a starting row.
    pub(crate) fn between(above: EntryFamily, below: EntryFamily) -> Vec<Spacer> {
        use EntryFamily::{Assistant, Reasoning, Tool, ToolCard, User};

        match (above, below) {
            // Two calls are one block: flush.
            (Tool, Tool) | (Tool, ToolCard) => Vec::new(),
            // A banded card closes on its own band edge, so it owes a bare row
            // after it, and the next card is a block of its own.
            (ToolCard, Tool) | (ToolCard, ToolCard) => vec![Spacer::bare()],
            (Tool | ToolCard, Assistant) | (Assistant, Tool | ToolCard) => vec![Spacer::bare()],
            // The margins of the two blocks between them close the pair.
            (User, User) => Vec::new(),
            (Reasoning, User) => Vec::new(),
            (User, _) | (_, User) => vec![Spacer::bare()],
            (Reasoning, _) | (_, Reasoning) => vec![Spacer::bare()],
            (_, _) => vec![Spacer::bare(), Spacer::bare()],
        }
    }

    /// The spacers owed after the last item, for the frame being planned.
    ///
    /// None: a block's close is its own margin, painted inside its rows, so a
    /// frame ends on the last block's own last row.
    pub(crate) fn trailing(_last: EntryFamily) -> Vec<Spacer> {
        Vec::new()
    }
}

// endregion: --- Rules

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/manager.rs"]
mod manager_test;

// endregion: --- Tests
