//! The mouse mapping: the wheel notch, the left press, the left drag, the left
//! release, the modifier the press carries, and the kinds the mapper drops.

use super::*;

use crate::interaction::input::TerminalMouse;

/// One mouse event of `kind` at a frame cell.
fn mouse_event(
    kind: crossterm::event::MouseEventKind,
    column: u16,
    row: u16,
) -> crossterm::event::Event {
    mouse_with(kind, column, row, crossterm::event::KeyModifiers::empty())
}

/// One mouse event of `kind` at a frame cell, under `modifiers`.
fn mouse_with(
    kind: crossterm::event::MouseEventKind,
    column: u16,
    row: u16,
    modifiers: crossterm::event::KeyModifiers,
) -> crossterm::event::Event {
    crossterm::event::Event::Mouse(crossterm::event::MouseEvent {
        kind,
        column,
        row,
        modifiers,
    })
}

#[test]
fn test_map_crossterm_event_mouse_wheel_maps_direction_and_position() {
    // -- Setup & Fixtures
    use crossterm::event::MouseEventKind;

    // -- Exec
    let up = map_crossterm_event_for_test(mouse_event(MouseEventKind::ScrollUp, 12, 7));
    let down = map_crossterm_event_for_test(mouse_event(MouseEventKind::ScrollDown, 3, 21));

    // -- Check
    assert_eq!(
        up,
        Some(TerminalEvent::Mouse(TerminalMouse {
            up: true,
            column: 12,
            row: 7,
        }))
    );
    assert_eq!(
        down,
        Some(TerminalEvent::Mouse(TerminalMouse {
            up: false,
            column: 3,
            row: 21,
        }))
    );
}

#[test]
fn test_map_crossterm_event_left_button_maps_press_drag_and_release() {
    // -- Setup & Fixtures
    use crossterm::event::{KeyModifiers, MouseButton, MouseEventKind};

    let press = mouse_event(MouseEventKind::Down(MouseButton::Left), 6, 3);
    let shifted = mouse_with(
        MouseEventKind::Down(MouseButton::Left),
        6,
        3,
        KeyModifiers::SHIFT,
    );
    let drag = mouse_event(MouseEventKind::Drag(MouseButton::Left), 8, 14);
    let release = mouse_event(MouseEventKind::Up(MouseButton::Left), 9, 15);

    // -- Exec
    let pressed = map_crossterm_event_for_test(press);
    let extended = map_crossterm_event_for_test(shifted);
    let dragged = map_crossterm_event_for_test(drag);
    let released = map_crossterm_event_for_test(release);

    // -- Check: a press carries the modifier state it came with; the motion and
    // the release name their cells.
    assert_eq!(
        pressed,
        Some(TerminalEvent::Press {
            column: 6,
            row: 3,
            shift: false,
        })
    );
    assert_eq!(
        extended,
        Some(TerminalEvent::Press {
            column: 6,
            row: 3,
            shift: true,
        })
    );
    assert_eq!(dragged, Some(TerminalEvent::Drag { column: 8, row: 14 }));
    assert_eq!(
        released,
        Some(TerminalEvent::Release { column: 9, row: 15 })
    );
}

#[test]
fn test_map_crossterm_event_mouse_non_gesture_kinds_are_dropped() {
    // -- Setup & Fixtures: every kind that names no gesture, and the drags of the
    // other buttons.
    use crossterm::event::{MouseButton, MouseEventKind};

    let kinds = [
        MouseEventKind::Moved,
        MouseEventKind::Up(MouseButton::Right),
        MouseEventKind::Drag(MouseButton::Right),
        MouseEventKind::Drag(MouseButton::Middle),
        MouseEventKind::Down(MouseButton::Right),
        MouseEventKind::ScrollLeft,
        MouseEventKind::ScrollRight,
    ];

    // -- Exec & Check
    for kind in kinds {
        let mapped = map_crossterm_event_for_test(mouse_event(kind, 5, 5));
        assert_eq!(mapped, None, "kind {kind:?} must be dropped");
    }
}
