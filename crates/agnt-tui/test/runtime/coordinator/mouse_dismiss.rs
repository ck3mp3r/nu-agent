//! The Q14 rule at the surface: a key dismisses the mouse selection, Esc ends the
//! press there and does nothing else, and the insert-mode textarea path — which
//! folds no key through the reducer — dismisses it the same way.

use super::*;

use agnt_render::transcript::entry::{MessageEntry, TranscriptEntry};
use agnt_render::transcript::ir::MessageRole;
use ratatui::layout::Rect;

use crate::interaction::input::{TerminalEvent, TerminalKey};
use crate::state::InputMode;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// The row width the pane paints at for the coordinator's 80-column frame.
const ROW_WIDTH: usize = 78;

/// A coordinator over ten user lines with the pane covering them, and a cell
/// selection the press anchored on the third row.
fn coordinator_with_selection(mode: InputMode) -> Result<RuntimeCoordinator> {
    let mut coordinator = RuntimeCoordinator::new(80, 24, None);
    coordinator.state.input.mode = mode;
    coordinator.state.scroll.transcript_area = Rect::new(0, 0, 80, 24);
    for index in 0..10 {
        coordinator
            .state
            .transcript
            .push_entry(TranscriptEntry::Message(MessageEntry {
                role: MessageRole::User,
                markdown: format!("line {index}"),
                timestamp_millis: None,
                model: None,
                agent: None,
            }));
    }
    coordinator.state.transcript.rebuild_memo(ROW_WIDTH);
    coordinator.state.scroll.total_visual_rows = coordinator.state.transcript.total_visual_rows();
    coordinator.handle_terminal_event(TerminalEvent::Press {
        column: 5,
        row: 2,
        shift: false,
    });
    assert!(
        coordinator.state.scroll.cell_selection.is_some(),
        "the press anchors a selection"
    );
    Ok(coordinator)
}

// endregion: --- Test Support

/// WHEN a typed character arrives in insert mode with a mouse selection active,
/// THE textarea keeps the draft and THE highlight clears (Q14).
#[test]
fn test_coordinator_typing_dismisses_the_mouse_selection() -> Result<()> {
    // -- Setup & Fixtures: an insert-mode surface with a selection anchored.
    let mut coordinator = coordinator_with_selection(InputMode::Insert)?;

    // -- Exec: one typed character, which the textarea owns.
    coordinator.handle_terminal_event(TerminalEvent::Key(TerminalKey::Char('x')));

    // -- Check: the highlight is gone, the mode is the composer's, the draft holds
    // the character.
    assert!(coordinator.state.scroll.cell_selection.is_none());
    assert_eq!(coordinator.state.input.mode, InputMode::Insert);
    assert_eq!(coordinator.textarea.lines().join("\n"), "x");
    Ok(())
}

/// WHEN Esc arrives in insert mode with a mouse selection active, THE selection
/// clears and the press does nothing else: the mode stays insert (Q14).
#[test]
fn test_coordinator_escape_clears_the_selection_and_ends_the_press() -> Result<()> {
    // -- Setup & Fixtures: an insert-mode surface with a selection anchored.
    let mut coordinator = coordinator_with_selection(InputMode::Insert)?;

    // -- Exec
    coordinator.handle_terminal_event(TerminalEvent::Key(TerminalKey::Esc));

    // -- Check: the highlight is gone and the escape did not leave insert mode.
    assert!(coordinator.state.scroll.cell_selection.is_none());
    assert_eq!(
        coordinator.state.input.mode,
        InputMode::Insert,
        "the press ends at the dismissal"
    );
    Ok(())
}
