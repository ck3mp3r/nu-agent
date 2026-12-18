//! The host's blocks: a settled turn's rows, the gate, the warning, and the two
//! presses a quit or a cancel takes — each painted above the live line.

use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::status::LoopStatus;

use super::host::{host, quit_on_ctrl_c};
use super::support::{plain, quit, run_turn, transcript};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Blocks

/// WHEN messages arrive, THEN each is folded once and its effect performed in
/// order, and a quit effect ends the cycle.
#[test]
fn test_host_folds_each_message_once_and_stops_on_quit() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, _, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: 100,
        rows: 30,
    })?;
    tx.send(LoopMsg::Key(LoopKey::Char('h')))?;
    tx.send(LoopMsg::Key(LoopKey::Char('i')))?;
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    tx.send(transcript(&["a settled row"]))?;
    quit(&tx)?;
    let mut effects = Vec::new();

    // -- Exec
    let outcome = host.run(|effect| {
        let stop = effect == Effect::Quit;
        effects.push(effect);
        if stop {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    });

    // -- Check
    outcome?;
    assert_eq!(
        effects,
        vec![
            Effect::None,
            Effect::None,
            Effect::None,
            run_turn("hi"),
            Effect::None,
            Effect::None,
            Effect::Quit,
        ],
        "one effect per message, in the order they arrived; the quit confirms on\n         the second Ctrl-C"
    );
    Ok(())
}

/// WHEN a first Ctrl-C arms the quit confirmation, THEN the live block carries the
/// hint row under the frame, in the status line's place.
#[test]
fn test_host_paints_the_quit_hint_while_an_arm_is_live() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: 80,
        rows: 40,
    })?;
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    quit(&tx)?;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check
    let painted = writer.painted();
    let hint = painted
        .find("Ctrl-C again to quit")
        .ok_or("the arm draws its hint row")?;
    assert!(
        painted[hint..].contains("○ anthropic/x"),
        "the hint stands above the footer: {painted:?}"
    );
    Ok(())
}

/// WHEN the cancel gesture is armed and then confirmed on a running turn, THEN the
/// live block carries the confirmation while it waits and the stop marker after the
/// press that asked for the cancel.
#[test]
fn test_host_paints_the_cancel_gesture_through_its_two_presses() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Resize {
        columns: 80,
        rows: 40,
    })?;
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    for ch in "the running prompt".chars() {
        tx.send(LoopMsg::Key(LoopKey::Char(ch)))?;
    }
    tx.send(LoopMsg::Key(LoopKey::Enter))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    tx.send(LoopMsg::Key(LoopKey::Esc))?;
    quit(&tx)?;
    let mut cancels = 0;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::CancelTurn {
            cancels += 1;
        }
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check: the arm invites the press, and the confirm leaves the marker.
    let painted = writer.painted();
    let armed = painted.find("Esc again to cancel").ok_or("the arm row")?;
    let stopped = painted.find("Turn stopped").ok_or("the stop marker")?;
    assert!(
        armed < stopped,
        "the arm is drawn before the press that spends it: {painted:?}"
    );
    assert!(
        painted[stopped..].contains("anthropic/x"),
        "the marker stands above the footer: {painted:?}"
    );
    assert_eq!(cancels, 1, "one armed press, one request");
    Ok(())
}

/// WHEN a settled turn paints, THEN its rows reach the writer above the prompt
/// line the loop keeps live.
#[test]
fn test_host_paints_the_settled_rows_above_the_live_line() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(transcript(&["row one", "row two"]))?;
    quit(&tx)?;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check
    let painted = writer.painted();
    assert!(
        painted.contains("\r row one\n\r row two\r\n"),
        "the rows are painted, each returned to column one: {painted:?}"
    );
    assert!(
        painted.contains("❯ ▏"),
        "the prompt line stays live: {painted:?}"
    );
    Ok(())
}

/// WHEN a gate opens, THEN the block the host keeps live is the card's: the input
/// frame's rows with the decision keys between them, and the prompt line not drawn
/// over it.
#[test]
fn test_host_paints_the_gate_while_it_is_open() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Gate(Box::new(super::support::gate_ask(
        "edit", false, None,
    ))))?;
    tx.send(LoopMsg::Key(LoopKey::Char('d')))?;
    quit(&tx)?;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check
    let painted = writer.painted();
    assert!(
        painted.contains("allow once"),
        "the keys are painted: {painted:?}"
    );
    assert!(
        painted.contains('\u{256d}'),
        "the card is the input frame's own rows: {painted:?}"
    );
    assert!(
        !painted.contains("[permission]"),
        "the ask's envelope is not painted: {painted:?}"
    );
    Ok(())
}

/// WHEN an ask carries a preview, THEN the card SHALL paint none of it: the
/// producer's rows are the transcript's pending tool band, so the card's cells are
/// the frame and the keys alone.
#[test]
fn test_host_paints_no_preview_in_the_card() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Gate(Box::new(super::support::gate_ask(
        "edit",
        true,
        Some("--- a\n+++ b".to_string()),
    ))))?;
    tx.send(LoopMsg::Key(LoopKey::Char('d')))?;
    quit(&tx)?;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check
    let painted = writer.painted();
    for row in ["--- a", "+++ b"] {
        assert!(
            !painted.contains(row),
            "the preview is the transcript's, not the card's ({row}): {painted:?}"
        );
    }
    Ok(())
}

/// WHEN a confirmed command has no runner here, THEN the host paints the row that
/// says so above the prompt line: the command does not vanish with the draft.
#[test]
fn test_host_paints_the_command_it_does_not_run() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::CommandUnrun("/help".to_string()))?;
    quit(&tx)?;

    // -- Exec
    host.run(|effect| {
        if effect == Effect::Quit {
            LoopFlow::Stop
        } else {
            LoopFlow::Continue
        }
    })?;

    // -- Check
    let painted = writer.painted();
    assert!(
        painted.contains("\r /help is not run by this surface\r\n"),
        "the confirmed command is answered, not dropped: {painted:?}"
    );
    assert!(
        painted.contains("❯ ▏"),
        "the prompt line stays live: {painted:?}"
    );
    Ok(())
}

/// WHEN the runtime narrates a warning, THEN it marks the status line and paints no
/// transcript row: a warning is transient footer state, so a resumed session replays
/// none.
#[test]
fn test_host_paints_a_warning_on_the_status_line_and_no_row() -> Result<()> {
    // -- Setup & Fixtures
    let (mut host, writer, tx) = host();
    tx.send(LoopMsg::Status(LoopStatus::new("anthropic/x", None)))?;
    tx.send(LoopMsg::Warning("nothing to compact".to_string()))?;
    quit(&tx)?;

    // -- Exec
    host.run(quit_on_ctrl_c)?;

    // -- Check
    let painted = plain(&writer.painted());
    assert!(
        painted.contains("nothing to compact"),
        "the status line carries the narration's words: {painted:?}"
    );
    assert!(
        !painted.contains("\rnothing to compact\r\n"),
        "and no row of it is left behind: {painted:?}"
    );
    Ok(())
}

// endregion: --- Blocks
