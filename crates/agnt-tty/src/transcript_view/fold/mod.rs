//! The drawer's transcript fold: the shared record → entry mapping over the
//! drawer's entry list.
//!
//! The mapping itself lives in `agnt_render`, so this surface cannot fold a
//! record differently from the pane. What stays here is what only a drawer has:
//! the entry list the mapping writes into, and the gate's door a call's own card
//! is planned through.

// region:    --- Modules

mod list;

// endregion: --- Modules

use std::path::PathBuf;

use agnt_kernel::{SessionRecord, ToolCall};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::fold::{Door, TranscriptFold as RecordFold};
use agnt_render::transcript::manager::TranscriptManager;
use list::FoldedList;

use crate::markdown_buffer::open_table_start;

// region:    --- Types

/// One turn's records folded into transcript entries.
#[derive(Debug, Clone, Default)]
pub(crate) struct TranscriptFold {
    /// The entries the drawer paints, in fold order.
    list: FoldedList,
    /// The one mapping both surfaces fold a record through.
    mapping: RecordFold,
    /// The gate's door, as this surface reaches it.
    door: GateDoor,
}

/// The gate's door, as this surface reaches it: the card a call's own arguments
/// answer, planned against the directory the mode read.
#[derive(Debug, Clone, Default)]
pub(super) struct GateDoor {
    /// The directory the session runs in. `None` means the surface was handed
    /// none, so it plans no card.
    cwd: Option<PathBuf>,
}

impl Door for GateDoor {
    fn door_card(&self, call: &ToolCall) -> Option<String> {
        let cwd = self.cwd.as_deref()?;
        agnt_runtime::tools::handler::pre_authorize_from_call_arguments(
            call.name.0.as_str(),
            &call.arguments,
            cwd,
        )
        .and_then(|output| output.preview)
    }
}

// endregion: --- Types

// region:    --- Constructors

impl TranscriptFold {
    /// Hand the fold the directory the session runs in, as the mode read it.
    ///
    /// A call's arguments name paths relative to that directory, so the card a
    /// builtin's own arguments answer is planned there. The value is the mode
    /// boundary's: this drawer never resolves one of its own.
    pub(crate) fn with_cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.door.cwd = Some(cwd.into());
        self
    }
}

// endregion: --- Constructors

// region:    --- Fold

impl TranscriptFold {
    /// The item list the fold writes into: the ordered truth the frame is planned
    /// from.
    pub(crate) fn manager(&self) -> &TranscriptManager {
        &self.list.manager
    }

    /// The entry at `index`, as the frame planned it.
    pub(crate) fn entry(&self, index: usize) -> Option<&TranscriptEntry> {
        self.list.manager.entry(index)
    }

    /// The newest entry still running, when one is: the row a surface keeps live
    /// while the turn runs.
    pub(crate) fn running(&self) -> Option<&TranscriptEntry> {
        self.mapping.running(&self.list)
    }

    /// The first entry a later record can still change.
    ///
    /// `None` means the frame is settled: every row it holds is final. A surface
    /// that has already printed the rows above this index prints nothing above
    /// it again.
    pub(crate) fn frontier(&self) -> Option<usize> {
        self.mapping.frontier()
    }

    /// Whether the open entry at `index` only extends its last row.
    ///
    /// A streamed answer block grows by appending, so a surface that scrolls its
    /// rows may print all but its last row. A block whose markdown ends inside a
    /// table that is still open is the exception: a table measures its columns from
    /// the whole table, so every row below the header is a row the next chunk
    /// re-pads.
    pub(crate) fn streams_last_row(&self, index: usize) -> bool {
        self.mapping.streams_last_row(&self.list, index) && !self.ends_open_table(index)
    }

    /// Whether the entry at `index` ends inside a table that is still open.
    ///
    /// The table's boundary is read off the markdown's own lines — the same
    /// reading the streamed buffer takes — so no row of the block is final until
    /// the table closes.
    fn ends_open_table(&self, index: usize) -> bool {
        let Some(TranscriptEntry::Message(message)) = self.list.manager.entry(index) else {
            return false;
        };
        open_table_start(&message.markdown).is_some()
    }

    /// Fold one record into the transcript.
    pub(crate) fn fold(&mut self, record: &SessionRecord) {
        self.mapping.apply(&mut self.list, record, &self.door, None);
    }

    /// Drop every entry: a session boundary leaves no row of the departed one.
    pub(crate) fn reset(&mut self) {
        self.mapping.clear();
        self.list.reset();
    }
}

// endregion: --- Fold
