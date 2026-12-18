//! The messages a turn leaves, the frames a tail arrives in, and the presses a
//! quit takes: what a suite sends a loop before it reads the paint back.

use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg, TurnRequest};
use crate::tty_loop::picker::PickerPools;

// region:    --- Support

/// A loop with an empty prompt line and no catalog behind its pickers.
pub(crate) fn model() -> LoopModel {
    LoopModel::new(120, PickerPools::default())
}

/// The message a settled turn leaves, with no usage: a paint test measures rows.
pub(crate) fn transcript(rows: &[&str]) -> LoopMsg {
    LoopMsg::Transcript {
        rows: rows.iter().map(|row| (*row).to_string()).collect(),
        usage: Vec::new(),
    }
}

/// One tail block of assistant prose, at the fold index `index`.
pub(crate) fn tail_message(index: usize, text: &str) -> crate::transcript_view::TailEntry {
    use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
    use agnt_render::transcript::ir::MessageRole;

    block(
        index,
        TranscriptEntry::Message(MessageEntry {
            role: MessageRole::Assistant,
            markdown: text.to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }),
    )
}

/// One tail block of a reasoning rail, at the fold index `index`: the text is the
/// reasoning the rail holds and the drawer opens on demand.
pub(crate) fn tail_rail(index: usize, thinking: &str) -> crate::transcript_view::TailEntry {
    use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry};
    use agnt_render::transcript::renderer::ItemStatus;

    block(
        index,
        TranscriptEntry::Reasoning(ReasoningEntry {
            status: ItemStatus::InProgress,
            thinking: Some(thinking.to_string()),
            redacted: false,
            elapsed_millis: None,
        }),
    )
}

/// The plan's block for one entry, as the live tail carries it: the rows the drawer
/// shaped at its own width.
fn block(
    index: usize,
    entry: agnt_render::transcript::entry::TranscriptEntry,
) -> crate::transcript_view::TailEntry {
    use agnt_render::LayoutPlanner;
    use agnt_render::transcript::manager::TranscriptManager;
    use agnt_render::transcript::render::RowContext;

    let mut manager = TranscriptManager::default();
    manager.append(entry.clone());
    let plan = LayoutPlanner::plan(
        &manager,
        &RowContext::new(crate::transcript_view::DEFAULT_WIDTH, false, 0),
    );
    let rows = plan
        .items
        .iter()
        .flat_map(|item| item.rows.iter().cloned())
        .collect();
    crate::transcript_view::TailEntry {
        index,
        entry: Some(entry),
        rows,
    }
}

/// The frame message one tail arrives in: nothing finished, these blocks open.
pub(crate) fn frame(tail: Vec<crate::transcript_view::TailEntry>) -> LoopMsg {
    LoopMsg::Frame(crate::transcript_view::StreamedRows {
        finished: Vec::new(),
        open: tail,
    })
}

/// The turn-start effect `prompt` becomes on a loop that holds no identity yet.
pub(crate) fn run_turn(prompt: &str) -> Effect {
    Effect::RunTurn(TurnRequest {
        prompt: prompt.to_string(),
        ..TurnRequest::default()
    })
}

/// The message a turn that settled nothing leaves, with no usage.
pub(crate) fn turn_failed(reason: &str) -> LoopMsg {
    LoopMsg::TurnFailed {
        reason: reason.to_string(),
        usage: Vec::new(),
    }
}

/// Send the presses a quit takes on this surface: the Ctrl-C that arms the
/// confirmation, then the one the loop stops on.
pub(crate) fn quit(tx: &std::sync::mpsc::Sender<LoopMsg>) -> core::result::Result<(), String> {
    for _ in 0..2 {
        tx.send(LoopMsg::Key(LoopKey::CtrlC))
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

// endregion: --- Support
