//! The mouse selection's lifetime: a transcript-cap eviction clears it in the same
//! fold pass that shifts the domain bookkeeping (Q7).

use super::*;

use agnt_render::transcript::entry::{ToolEntry, TranscriptEntry};
use agnt_render::transcript::ir::ToolName;
use agnt_render::transcript::renderer::ItemStatus;
use agnt_runtime::protocol::events::ToolCall;

use crate::state::AppState;
use crate::test_support::{fold_record, prompt_record};

// region:    --- Test Support

/// The transcript entry cap production enforces.
const MAX_TRANSCRIPT_ENTRIES: usize = 2000;

/// A tool entry carrying no content: cap filler.
fn filler() -> TranscriptEntry {
    let call = ToolCall::new(
        ToolName("read".to_string()),
        agnt_runtime::tools::handler::ToolSource::Unknown,
        "",
    );
    TranscriptEntry::Tool(ToolEntry {
        call,
        preview: None,
        result: None,
        status: ItemStatus::InProgress,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

/// A cell selection anchored on some content.
fn anchored_selection() -> CellSelection {
    let anchor = CellAnchor {
        entry_id: 1,
        plan_row: 0,
        column: 4,
    };
    CellSelection {
        anchor,
        cursor: anchor,
    }
}

// endregion: --- Test Support

#[test]
fn test_selection_clears_in_the_fold_pass_that_evicts() -> Result<()> {
    // -- Setup & Fixtures: a transcript at the cap with an active cell selection.
    let mut state = AppState::default();
    for index in 0..MAX_TRANSCRIPT_ENTRIES {
        state.transcript.push_entry(filler());
        assert_eq!(
            state.transcript.len(),
            index + 1,
            "the cap holds the filler"
        );
    }
    state.scroll.cell_selection = Some(anchored_selection());

    // -- Exec: one record folds in, so the cap evicts the oldest entry.
    let changed = fold_record(&mut state, prompt_record("evict me", None, None, None));

    // -- Check: the selection is gone with the entry its row stood in.
    assert!(changed);
    assert_eq!(state.transcript.len(), MAX_TRANSCRIPT_ENTRIES);
    assert!(
        state.scroll.cell_selection.is_none(),
        "eviction clears the selection"
    );
    Ok(())
}

#[test]
fn test_selection_survives_a_fold_that_evicts_nothing() -> Result<()> {
    // -- Setup & Fixtures: a short transcript with an active cell selection.
    let mut state = AppState::default();
    state.scroll.cell_selection = Some(anchored_selection());

    // -- Exec
    fold_record(&mut state, prompt_record("keep me", None, None, None));

    // -- Check: no eviction, no clear.
    assert!(state.scroll.cell_selection.is_some());
    Ok(())
}
