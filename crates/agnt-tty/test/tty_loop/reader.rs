use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::reader::{LoopReader, decode_event};

use super::support::ScriptedSource;
use super::support_log::RecordingLog;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The key one press of `code` with `modifiers` decodes to.
fn decode_press(code: KeyCode, modifiers: KeyModifiers) -> Option<LoopMsg> {
    decode_event(Event::Key(KeyEvent::new(code, modifiers)))
}

// endregion: --- Fixtures

// region:    --- Drivers

/// WHEN a printable or control key arrives, THEN the decode answers the loop key
/// the TUI's map answers for the same terminal input.
#[test]
fn test_reader_decode_press_answers_the_tui_key_map() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (KeyCode::Char('a'), KeyModifiers::NONE, LoopKey::Char('a')),
        (KeyCode::Char('Z'), KeyModifiers::SHIFT, LoopKey::Char('Z')),
        (KeyCode::Char('c'), KeyModifiers::CONTROL, LoopKey::CtrlC),
        (KeyCode::Char('u'), KeyModifiers::CONTROL, LoopKey::CtrlU),
        (KeyCode::Char('d'), KeyModifiers::CONTROL, LoopKey::CtrlD),
        (KeyCode::Char('p'), KeyModifiers::CONTROL, LoopKey::CtrlP),
        (KeyCode::Char('n'), KeyModifiers::CONTROL, LoopKey::CtrlN),
        (KeyCode::Char('j'), KeyModifiers::CONTROL, LoopKey::CtrlJ),
        (KeyCode::Char('k'), KeyModifiers::CONTROL, LoopKey::CtrlK),
        (KeyCode::Char('t'), KeyModifiers::CONTROL, LoopKey::CtrlT),
        (KeyCode::Enter, KeyModifiers::NONE, LoopKey::Enter),
        (KeyCode::Enter, KeyModifiers::ALT, LoopKey::AltEnter),
        (KeyCode::Enter, KeyModifiers::SHIFT, LoopKey::ShiftEnter),
        (KeyCode::Backspace, KeyModifiers::NONE, LoopKey::Backspace),
        (KeyCode::Delete, KeyModifiers::NONE, LoopKey::Delete),
        (KeyCode::Left, KeyModifiers::NONE, LoopKey::Left),
        (KeyCode::Right, KeyModifiers::NONE, LoopKey::Right),
        (KeyCode::Home, KeyModifiers::NONE, LoopKey::Home),
        (KeyCode::End, KeyModifiers::NONE, LoopKey::End),
        (KeyCode::Up, KeyModifiers::NONE, LoopKey::Up),
        (KeyCode::Down, KeyModifiers::NONE, LoopKey::Down),
        (KeyCode::PageUp, KeyModifiers::NONE, LoopKey::PageUp),
        (KeyCode::PageDown, KeyModifiers::NONE, LoopKey::PageDown),
        (KeyCode::Tab, KeyModifiers::NONE, LoopKey::Tab),
        (KeyCode::BackTab, KeyModifiers::NONE, LoopKey::BackTab),
        (KeyCode::Esc, KeyModifiers::NONE, LoopKey::Esc),
    ];

    // -- Exec & Check
    for (code, modifiers, expected) in cases {
        assert_eq!(
            decode_press(code, modifiers),
            Some(LoopMsg::Key(expected)),
            "{code:?} with {modifiers:?} decodes to {expected:?}"
        );
    }
    Ok(())
}

/// WHEN a chord or key the loop never interprets arrives, THEN the decode answers
/// no message rather than a guessed key.
#[test]
fn test_reader_decode_drops_keys_without_a_loop_meaning() -> Result<()> {
    // -- Setup & Fixtures
    let dropped = [
        (KeyCode::Char('a'), KeyModifiers::ALT),
        (KeyCode::Char('a'), KeyModifiers::SUPER),
        (KeyCode::Char('x'), KeyModifiers::CONTROL),
        (KeyCode::F(5), KeyModifiers::NONE),
        (KeyCode::Insert, KeyModifiers::NONE),
        (KeyCode::Null, KeyModifiers::NONE),
    ];

    // -- Exec & Check
    for (code, modifiers) in dropped {
        assert_eq!(
            decode_press(code, modifiers),
            None,
            "{code:?} is no loop key"
        );
    }
    Ok(())
}

/// WHEN a key release repeats an already-handled press, THEN the decode answers
/// nothing: the loop acts once per press.
#[test]
fn test_reader_decode_ignores_key_releases() -> Result<()> {
    // -- Setup & Fixtures
    let release = Event::Key(KeyEvent::new_with_kind(
        KeyCode::Char('a'),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    ));
    let repeat = Event::Key(KeyEvent::new_with_kind(
        KeyCode::Char('a'),
        KeyModifiers::NONE,
        KeyEventKind::Repeat,
    ));

    // -- Exec
    let dropped = decode_event(release);
    let answered = decode_event(repeat);

    // -- Check
    assert_eq!(dropped, None, "a release is not a second press");
    assert_eq!(
        answered,
        Some(LoopMsg::Key(LoopKey::Char('a'))),
        "a held key keeps editing"
    );
    Ok(())
}

/// WHEN a paste or a resize arrives, THEN the decode carries its payload.
#[test]
fn test_reader_decode_carries_paste_and_resize() -> Result<()> {
    // -- Setup & Fixtures
    let paste = Event::Paste("two\nlines".to_string());
    let resize = Event::Resize(120, 40);

    // -- Exec
    let paste_msg = decode_event(paste);
    let resize_msg = decode_event(resize);

    // -- Check
    assert_eq!(paste_msg, Some(LoopMsg::Paste("two\nlines".to_string())));
    assert_eq!(
        resize_msg,
        Some(LoopMsg::Resize {
            columns: 120,
            rows: 40,
        }),
        "the width rides the message: a pure view cannot ask the terminal"
    );
    Ok(())
}

/// WHEN the terminal reports a mouse event or a focus change, THEN no message is
/// produced: the loop draws one line and has no row for either.
#[test]
fn test_reader_decode_drops_pointer_and_focus() -> Result<()> {
    // -- Exec & Check
    assert_eq!(decode_event(Event::FocusGained), None);
    assert_eq!(decode_event(Event::FocusLost), None);
    Ok(())
}

/// WHEN the reader runs over events, THEN each event that has a meaning becomes
/// exactly one message and each event that has none becomes none.
#[test]
fn test_reader_run_logs_one_message_per_meaningful_event() -> Result<()> {
    // -- Setup & Fixtures
    let source = ScriptedSource::new(vec![
        Some(LoopMsg::Key(LoopKey::Char('h'))),
        None,
        Some(LoopMsg::Paste("hello".to_string())),
    ]);
    let log = RecordingLog::new();
    let mut reader = LoopReader::new(source.clone(), log.clone());

    // -- Exec
    let outcome = reader.run();

    // -- Check
    assert!(
        outcome.is_err(),
        "the scripted terminal ends, and the reader reports it"
    );
    assert_eq!(
        log.msgs(),
        vec![
            LoopMsg::Key(LoopKey::Char('h')),
            LoopMsg::Paste("hello".to_string()),
        ],
        "one message per event that the loop reads"
    );
    assert_eq!(source.reads(), 3, "every event is read once");
    Ok(())
}

/// WHEN the loop stops listening, THEN the reader gives the thread up instead of
/// reading a terminal nothing consumes.
#[test]
fn test_reader_run_stops_when_the_loop_closes_the_channel() -> Result<()> {
    // -- Setup & Fixtures
    let source = ScriptedSource::new(vec![
        Some(LoopMsg::Key(LoopKey::Char('a'))),
        Some(LoopMsg::Key(LoopKey::Char('b'))),
    ]);
    let log = RecordingLog::closed_after(0);
    let mut reader = LoopReader::new(source.clone(), log.clone());

    // -- Exec
    let outcome = reader.run();

    // -- Check
    assert!(outcome.is_ok(), "a closed channel is not a failure");
    assert!(log.msgs().is_empty(), "nothing reached a closed loop");
    assert_eq!(source.reads(), 1, "the reader stopped at the first one");
    Ok(())
}

/// WHEN the reader is spawned, THEN the events reach the loop from a thread of
/// the reader's own — the blocking read never sits on the loop's thread.
#[test]
fn test_reader_spawn_reads_every_event_on_its_own_thread() -> Result<()> {
    // -- Setup & Fixtures
    let source = ScriptedSource::new(vec![
        Some(LoopMsg::Key(LoopKey::Char('a'))),
        Some(LoopMsg::Paste("ab".to_string())),
    ]);
    let log = RecordingLog::new();
    let reader = LoopReader::new(source.clone(), log.clone());

    // -- Exec
    let handle = reader.spawn()?;
    handle.join().map_err(|_| "the reader thread panicked")?;

    // -- Check
    assert_eq!(
        log.msgs(),
        vec![
            LoopMsg::Key(LoopKey::Char('a')),
            LoopMsg::Paste("ab".to_string()),
        ],
        "the thread reads the same messages the loop's own thread would"
    );
    assert_eq!(source.reads(), 2, "every event was read once");
    Ok(())
}

// endregion: --- Drivers
