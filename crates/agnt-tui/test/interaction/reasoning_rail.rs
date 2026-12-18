//! The thinking rail's toggles: `Ctrl-t` on the current rail, a click on the one
//! under the pointer, and the independence of two rails' state.

use super::*;

use crate::interaction::reducer::RenderInput;
use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord};
use agnt_render::transcript::entry::{MessageEntry, ReasoningEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use agnt_render::transcript::renderer::ItemStatus;
use ratatui::layout::Rect;

// region:    --- Test Support

/// Fold one settled rail into `state`, returning its index.
fn fold_rail(state: &mut AppState, thinking: &str, elapsed_millis: Option<u64>) -> Result<usize> {
    let record = SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference: InferenceId::mint(),
        thinking: Some(thinking.to_string()),
        redacted: false,
        elapsed_millis,
    });
    let _ = state.reduce(RenderInput::Record(&record), None);
    state
        .transcript
        .len()
        .checked_sub(1)
        .ok_or_else(|| "the rail must be pushed".into())
}

/// A surface whose transcript is measured at 80 columns, with the transcript
/// pane covering the whole screen and the view at its top.
fn measured_state() -> AppState {
    let mut state = AppState::default();
    state
        .transcript
        .push_entry(TranscriptEntry::Message(MessageEntry {
            role: MessageRole::Assistant,
            markdown: "an answer".to_string(),
            timestamp_millis: None,
            model: None,
            agent: None,
        }));
    state.scroll.transcript_area = Rect::new(0, 0, 80, 30);
    state.scroll.scroll_offset = 0;
    state.transcript.rebuild_memo(80);
    state
}

/// A click at the first row of entry `index`.
fn click_on(state: &AppState, index: usize) -> TerminalEvent {
    let row = state
        .transcript
        .frame_plan()
        .items
        .iter()
        .filter(|item| item.rows.is_empty())
        .find(|item| item.index == index)
        .map_or(0, |item| item.rect.row);
    TerminalEvent::Click {
        column: 1,
        row: u16::try_from(row).unwrap_or(u16::MAX),
    }
}

// endregion: --- Test Support

/// WHEN a click lands on a rail row, THE rail TOGGLES inline; a click on any
/// other row, or outside the pane, changes nothing at all.
#[test]
fn test_reasoning_rail_click_toggles_only_the_clicked_rail() -> Result<()> {
    // -- Setup & Fixtures: one message row, then a rail.
    let mut state = measured_state();
    let rail = fold_rail(&mut state, "a thought", Some(1_200))?;
    state.transcript.rebuild_memo(80);
    assert!(!state.transcript.is_reasoning_expanded(rail));

    // -- Exec: a click on the message row above the rail.
    let on_message = click_on(&state, 0);
    let changed = state.reduce_terminal_event(&on_message, None);

    // -- Check: an ordinary row is inert.
    assert!(!changed, "a click on a message row does nothing");
    assert!(!state.transcript.is_reasoning_expanded(rail));

    // -- Exec: a click outside the transcript pane.
    let outside = TerminalEvent::Click { column: 1, row: 40 };
    let changed = state.reduce_terminal_event(&outside, None);

    // -- Check
    assert!(!changed, "a click outside the pane does nothing");
    assert!(!state.transcript.is_reasoning_expanded(rail));

    // -- Exec: a click on the rail.
    let on_rail = click_on(&state, rail);
    let changed = state.reduce_terminal_event(&on_rail, None);

    // -- Check: it opens, and a second click closes it.
    assert!(changed, "a click on a rail repaints");
    assert!(state.transcript.is_reasoning_expanded(rail));
    state.reduce_terminal_event(&on_rail, None);
    assert!(!state.transcript.is_reasoning_expanded(rail));
    Ok(())
}

/// WHEN two rails exist, THE toggles are independent: opening one never opens
/// or closes the other, and `Ctrl-t` reaches the newest.
#[test]
fn test_reasoning_rail_state_is_independent_per_rail() -> Result<()> {
    // -- Setup & Fixtures: two settled rails.
    let mut state = measured_state();
    let first = fold_rail(&mut state, "first thought", Some(800))?;
    let second = fold_rail(&mut state, "second thought", Some(1_600))?;
    state.transcript.rebuild_memo(80);

    // -- Exec: `Ctrl-t` opens the newest rail only.
    let changed = state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::CtrlT), None);

    // -- Check
    assert!(changed);
    assert!(state.transcript.is_reasoning_expanded(second));
    assert!(
        !state.transcript.is_reasoning_expanded(first),
        "opening one rail leaves the other as it was"
    );

    // -- Exec: a click on the first rail opens it too, leaving the second open.
    let on_first = click_on(&state, first);
    state.reduce_terminal_event(&on_first, None);

    // -- Check
    assert!(state.transcript.is_reasoning_expanded(first));
    assert!(
        state.transcript.is_reasoning_expanded(second),
        "opening the other rail never collapses the newest"
    );

    // -- Exec & Check: `Ctrl-t` again closes the newest and leaves the first.
    state.reduce_terminal_event(&TerminalEvent::Key(TerminalKey::CtrlT), None);
    assert!(!state.transcript.is_reasoning_expanded(second));
    assert!(state.transcript.is_reasoning_expanded(first));
    Ok(())
}

/// The rail's one-liner is the elapsed measure the producer reported, and a rail
/// with none shows the name alone.
#[test]
fn test_reasoning_rail_one_liner_shows_the_elapsed_measure() -> Result<()> {
    // -- Setup & Fixtures
    let measured = ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some("a thought".to_string()),
        redacted: false,
        elapsed_millis: Some(1_240),
    };
    let unmeasured = ReasoningEntry {
        elapsed_millis: None,
        ..measured.clone()
    };

    // -- Exec & Check
    assert_eq!(measured.summary(), "1.2s");
    assert_eq!(unmeasured.summary(), "", "no measure, no one-liner suffix");
    Ok(())
}
