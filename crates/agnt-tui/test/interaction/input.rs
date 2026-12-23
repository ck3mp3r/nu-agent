use crate::interaction::{
    cancel::CancelController,
    input::{
        Key, TerminalEvent, TerminalKey, TerminalMouse, TerminalResize, UiInput, map_terminal_event,
    },
};
use crate::state::{AppState, InputMode, UiPhase};
use crate::test_support::{fold_record, inference_started, prompt_record};

#[test]
fn table_driven_key_mapping_to_the_system_vocabulary() {
    let cases = [
        (TerminalKey::Char('a'), Key::Char('a')),
        (TerminalKey::Char(' '), Key::Char(' ')),
        (TerminalKey::Enter, Key::Enter),
        (TerminalKey::AltEnter, Key::AltEnter),
        (TerminalKey::ShiftEnter, Key::ShiftEnter),
        (TerminalKey::Backspace, Key::Backspace),
        (TerminalKey::Delete, Key::Delete),
        (TerminalKey::Left, Key::Left),
        (TerminalKey::Right, Key::Right),
        (TerminalKey::Home, Key::Home),
        (TerminalKey::End, Key::End),
        (TerminalKey::Up, Key::Up),
        (TerminalKey::Down, Key::Down),
        (TerminalKey::PageUp, Key::PageUp),
        (TerminalKey::PageDown, Key::PageDown),
        (TerminalKey::CtrlU, Key::CtrlU),
        (TerminalKey::CtrlD, Key::CtrlD),
        (TerminalKey::CtrlP, Key::CtrlP),
        (TerminalKey::CtrlN, Key::CtrlN),
        (TerminalKey::CtrlJ, Key::CtrlJ),
        (TerminalKey::CtrlK, Key::CtrlK),
        (TerminalKey::Tab, Key::Tab),
        (TerminalKey::BackTab, Key::BackTab),
        (TerminalKey::Esc, Key::Esc),
        (TerminalKey::CtrlC, Key::CtrlC),
    ];

    for (terminal_key, key) in cases {
        let event = TerminalEvent::Key(terminal_key);
        assert_eq!(
            map_terminal_event(&event),
            Some(UiInput::KeyPressed { key }),
            "{terminal_key:?}"
        );
    }

    // Paste stays at the coordinator: the clipboard writes the textarea, so the
    // reducer never sees it.
    assert_eq!(
        map_terminal_event(&TerminalEvent::Paste("pasted".to_string())),
        None
    );
}

/// The input lock keeps the draft alive: the reducer drops the editing keys the
/// coordinator owns, and Enter still folds the dispatched text into the prompt
/// queue. Escape and quit stay live.
#[test]
fn test_interaction_input_locked_queues_submit_and_drops_editing_keys() {
    // -- Setup & Fixtures: a running turn with a drafted submit text.
    let mut state = AppState::default();
    fold_record(&mut state, prompt_record("work", None, None, None));
    fold_record(&mut state, inference_started());
    // The turn start sets the lock; the reducer gate is what this test drives.
    state.input_locked = true;
    assert!(state.input_locked, "a running turn locks the input");
    let _ = state.take_next_prompt_for_execution();
    state.input.pending_submit_text = Some("draft".to_string());

    // -- Exec & Check: the submit key queues the dispatched draft.
    let changed = state.reduce(UiInput::KeyPressed { key: Key::Enter }, None);
    assert!(changed, "a locked submit queues the draft");
    assert_eq!(state.input.pending_submit_text, None);
    assert_eq!(state.pending_prompt_count(), 1);
    assert_eq!(
        state.prompt_items().last().map(|p| p.prompt_text.as_str()),
        Some("draft"),
        "a locked submit queues the dispatched text"
    );

    // -- Exec & Check: an editing key is dropped.
    let changed = state.reduce(
        UiInput::KeyPressed {
            key: Key::Char('a'),
        },
        None,
    );
    assert!(!changed, "a locked edit changes nothing");

    // -- Exec & Check: escape is not an editing key: it leaves insert mode and
    // arms the turn-cancel confirmation.
    let changed = state.reduce(UiInput::KeyPressed { key: Key::Esc }, None);
    assert!(changed);
    assert_eq!(state.input.mode, InputMode::Normal);
    assert_eq!(state.phase, UiPhase::AbortPending);

    // -- Exec & Check: quit stays live: it cancels the turn and quits.
    let cancel_controller = CancelController::default();
    let changed = state.reduce(
        UiInput::KeyPressed { key: Key::CtrlC },
        Some(&cancel_controller),
    );
    assert!(changed);
    assert!(state.quit_requested);
    assert!(cancel_controller.is_cancel_requested());
}

#[test]
fn test_map_terminal_event_resize_maps_to_resized_dimensions() {
    // -- Setup & Fixtures
    let event = TerminalEvent::Resize(TerminalResize {
        columns: 120,
        rows: 42,
    });

    // -- Exec
    let actual = map_terminal_event(&event);

    // -- Check
    assert_eq!(
        actual,
        Some(UiInput::Resized {
            width: 120,
            height: 42
        })
    );
}

#[test]
fn test_map_terminal_event_drag_maps_to_dragged() {
    // -- Setup & Fixtures
    let event = TerminalEvent::Drag { column: 6, row: 11 };

    // -- Exec
    let actual = map_terminal_event(&event);

    // -- Check
    assert_eq!(actual, Some(UiInput::Dragged { column: 6, row: 11 }));
}

#[test]
fn test_map_terminal_event_press_and_release_keep_the_shift_flag() {
    // -- Setup & Fixtures: a plain press, a Shift press, and a release.
    let plain = TerminalEvent::Press {
        column: 6,
        row: 11,
        shift: false,
    };
    let shifted = TerminalEvent::Press {
        column: 6,
        row: 11,
        shift: true,
    };
    let release = TerminalEvent::Release { column: 8, row: 13 };

    // -- Exec & Check
    assert_eq!(
        map_terminal_event(&plain),
        Some(UiInput::Pressed {
            column: 6,
            row: 11,
            shift: false,
        })
    );
    assert_eq!(
        map_terminal_event(&shifted),
        Some(UiInput::Pressed {
            column: 6,
            row: 11,
            shift: true,
        })
    );
    assert_eq!(
        map_terminal_event(&release),
        Some(UiInput::Released { column: 8, row: 13 })
    );
}

#[test]
fn test_map_terminal_event_mouse_wheel_maps_to_wheel_scrolled() {
    // -- Setup & Fixtures
    let wheel_up = TerminalEvent::Mouse(TerminalMouse {
        up: true,
        column: 9,
        row: 4,
    });
    let wheel_down = TerminalEvent::Mouse(TerminalMouse {
        up: false,
        column: 2,
        row: 18,
    });

    // -- Exec & Check
    assert_eq!(
        map_terminal_event(&wheel_up),
        Some(UiInput::WheelScrolled {
            up: true,
            column: 9,
            row: 4
        })
    );
    assert_eq!(
        map_terminal_event(&wheel_down),
        Some(UiInput::WheelScrolled {
            up: false,
            column: 2,
            row: 18
        })
    );
}
