//! The mouse gesture suite's shared fixtures: the surfaces and the fold helpers
//! every arm reads a gesture through. The arms live in the topical sub-files; each
//! pulls these in with `use super::*;`.

use super::*;

use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord};
use agnt_render::transcript::entry::TranscriptEntry;
use agnt_render::transcript::ir::MessageRole;
use ratatui::layout::Rect;

use crate::interaction::input::TerminalEvent;
use crate::interaction::reducer::RenderInput;
use crate::state::ActivePicker;
use crate::state::InfoPanel;

// region:    --- Test Support

/// The row width the pane paints at for the 80-column content area of the test
/// frame.
const ROW_WIDTH: usize = 78;

/// An idle surface over a rendered transcript of `total_visual_rows` user lines,
/// the pane covering rows 0..30 of an 80-column frame.
fn drag_state(mode: InputMode, total_visual_rows: usize) -> AppState {
    let mut state = AppState {
        input: InputState::default().with_mode(mode),
        scroll: ScrollState {
            transcript_area: Rect::new(0, 0, 80, 30),
            ..Default::default()
        },
        ..Default::default()
    };
    for i in 0..total_visual_rows {
        push_user_line(&mut state, format!("line {i}"));
    }
    state.transcript.rebuild_memo(ROW_WIDTH);
    state.scroll.total_visual_rows = state.transcript.total_visual_rows();
    state
}

/// An idle surface over one assistant line whose content is `text`, and the plan row
/// that content sits on: an assistant block opens on its content, with no bled
/// margin row ahead of it.
fn prose_state(mode: InputMode, text: &str) -> Result<(AppState, u16)> {
    let mut state = AppState {
        input: InputState::default().with_mode(mode),
        scroll: ScrollState {
            transcript_area: Rect::new(0, 0, 80, 30),
            ..Default::default()
        },
        ..Default::default()
    };
    state
        .transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::Assistant,
            markdown: text.to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    state.transcript.rebuild_memo(ROW_WIDTH);
    state.scroll.total_visual_rows = state.transcript.total_visual_rows();
    let row = block_row(&state, 0)?;
    Ok((state, u16::try_from(row)?))
}

/// A settled reasoning rail first, then an answer line under it: the pair the
/// click-versus-drag split is read on (Q10).
fn rail_state() -> Result<AppState> {
    let mut state = AppState {
        input: InputState::default().with_mode(InputMode::Normal),
        scroll: ScrollState {
            transcript_area: Rect::new(0, 0, 80, 30),
            ..Default::default()
        },
        ..Default::default()
    };
    let rail_record = SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference: InferenceId::mint(),
        thinking: Some("a thought".to_string()),
        redacted: false,
        elapsed_millis: Some(1_200),
    });
    let _ = state.reduce(RenderInput::Record(&rail_record), None);
    state
        .transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::Assistant,
            markdown: "an answer".to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    state.transcript.rebuild_memo(ROW_WIDTH);
    state.scroll.total_visual_rows = state.transcript.total_visual_rows();
    Ok(state)
}

/// The first plan row of entry `index`'s own block.
fn block_row(state: &AppState, index: usize) -> Result<usize> {
    state
        .transcript
        .frame_plan()
        .items
        .iter()
        .filter(|item| item.rows.is_empty())
        .find(|item| item.index == index)
        .map(|item| item.rect.row)
        .ok_or_else(|| format!("entry {index} has a planned row").into())
}

/// Fold one press at `(column, row)` through the reducer.
fn fold_press(state: &mut AppState, column: u16, row: u16) -> bool {
    fold_shift_press(state, column, row, false)
}

/// Fold one press at `(column, row)` through the reducer, with `shift` held.
fn fold_shift_press(state: &mut AppState, column: u16, row: u16, shift: bool) -> bool {
    state.reduce(UiInput::Pressed { column, row, shift }, None)
}

/// Fold one drag through the reducer.
fn fold_drag(state: &mut AppState, column: u16, row: u16) -> bool {
    state.reduce(UiInput::Dragged { column, row }, None)
}

/// Fold one release through the reducer.
fn fold_release(state: &mut AppState, column: u16, row: u16) -> bool {
    state.reduce(UiInput::Released { column, row }, None)
}

/// Fold a whole click: the press, then the release on the same cell.
fn fold_click(state: &mut AppState, column: u16, row: u16) -> bool {
    let pressed = fold_press(state, column, row);
    let released = fold_release(state, column, row);
    pressed | released
}

// endregion: --- Test Support

// region:    --- Modules

#[path = "drag/dismiss.rs"]
mod dismiss;

#[path = "drag/gesture.rs"]
mod gesture;

#[path = "drag/picker.rs"]
mod picker;

#[path = "drag/release.rs"]
mod release;

#[path = "drag/units.rs"]
mod units;

// endregion: --- Modules
