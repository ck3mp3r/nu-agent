//! The cancel gesture through the prompt line's keys: the empty line's Enter, the
//! busy `Esc` arm and its confirmation, the window the arm lives for, and the notice
//! a lost arm leaves.
//!
//! Each test is one row of the chain the docs define: the rail-fold arm comes first,
//! then the cancel arm on a running turn, and the stop marker the cancel asks for
//! outlives the turn it stopped until the next turn starts.

use std::time::Duration;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::report::{AttachedSession, SwitchReport};
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::status::{LoopStatus, StatusNote};
use crate::tty_loop::test::support::{
    frame, key, model, run_turn, tail_message, tail_rail, transcript, type_text,
};

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A loop whose line a turn owns, with `queued` prompts stacked behind it.
fn busy(queued: &[&str]) -> LoopModel {
    let mut model = model();
    type_text(&mut model, "the running prompt");
    key(&mut model, LoopKey::Enter);
    for prompt in queued {
        type_text(&mut model, prompt);
        key(&mut model, LoopKey::Enter);
    }
    model
}

// endregion:    --- Fixtures

// region:    --- Empty line

/// WHEN Enter arrives on an empty line while a turn runs with a prompt queued, THEN
/// the loop asks for the turn to stop and the queue is left exactly as it stood: the
/// stacked prompts are what the cancelled turn's settle drains.
#[test]
fn test_model_enter_on_the_empty_line_cancels_the_running_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&["the queued prompt"]);

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(effect, Effect::CancelTurn, "the press is the cancel");
    assert_eq!(model.composer().draft(), "", "the empty line stays empty");
    assert_eq!(
        model
            .composer()
            .queue()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        vec!["the queued prompt"],
        "the queue is untouched: the settle drains it"
    );
    Ok(())
}

/// WHEN Enter arrives on an empty line while the loop is idle, THEN nothing happens:
/// there is no turn to stop.
#[test]
fn test_model_enter_on_the_empty_line_while_idle_does_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(model.message(), None, "no line is written for it");
    Ok(())
}

/// WHEN Enter arrives on an empty line while a turn runs with nothing queued, THEN
/// nothing happens: the cancel is the press that has a prompt to run after it.
#[test]
fn test_model_enter_on_the_empty_line_with_no_queue_does_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(model.message(), None, "no line is written for it");
    Ok(())
}

// endregion:    --- Empty line

// region:    --- Stop marker

/// WHEN a cancel is asked for, THEN the status line reads `Turn stopped` until the
/// next turn starts — and the queued prompt runs as that turn.
#[test]
fn test_model_cancel_shows_the_stop_marker_until_the_next_turn_starts() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&["the queued prompt"]);
    key(&mut model, LoopKey::Enter);
    assert_eq!(model.message(), Some(&StatusNote::TurnStopped));

    // -- Exec
    let drained = model.update(transcript(&["a settled row"]));

    // -- Check: the settle spends the marker, and the queue runs as the next turn.
    assert_eq!(drained, run_turn("the queued prompt"));
    assert_eq!(
        model.message(),
        None,
        "a turn starting takes the marker of the turn before it"
    );
    Ok(())
}

/// WHEN a cancel is asked for and the surface then moves to another session, THEN the
/// marker leaves with the session it was written in.
#[test]
fn test_model_stop_marker_leaves_with_the_session_it_was_written_in() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&["the queued prompt"]);
    key(&mut model, LoopKey::Enter);

    // -- Exec
    model.update(LoopMsg::SwitchApplied(SwitchReport::Session(Ok(
        AttachedSession::new(Vec::new(), LoopStatus::new("test/model", None)),
    ))));

    // -- Check
    assert_eq!(model.message(), None, "the marker is the session's");
    Ok(())
}

// endregion:    --- Stop marker

// region:    --- The Esc arm

/// WHEN a bare Esc lands on a running turn with no live arm, THEN the cancel is armed
/// and asked for nothing.
#[test]
fn test_model_esc_arms_the_cancel_on_a_running_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None, "the first press only arms");
    assert!(model.cancel_armed(), "the arm is what the next press reads");
    assert_eq!(model.message(), Some(&StatusNote::CancelArmed));
    Ok(())
}

/// WHEN a second Esc lands inside the arm's window, THEN the cancel is asked for and
/// the confirmation leaves the status line.
#[test]
fn test_model_esc_confirms_the_armed_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);
    key(&mut model, LoopKey::Esc);

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::CancelTurn);
    assert!(
        !model.cancel_armed(),
        "the arm leaves with the press that used it"
    );
    assert_eq!(
        model.message(),
        Some(&StatusNote::TurnStopped),
        "the stop marker is what the confirmed press leaves"
    );
    Ok(())
}

/// WHEN the press after an arm finds the message expired, THEN the arm is swept and
/// armed again: no cancel fires out of a press nobody confirmed.
#[test]
fn test_model_esc_rearms_after_the_message_expired() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);
    model.message_window = Duration::ZERO;
    key(&mut model, LoopKey::Esc);
    model.message_window = Duration::from_secs(5);

    // -- Exec
    let expired = key(&mut model, LoopKey::Esc);
    let armed = model.cancel_armed();
    let confirmed = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(
        expired,
        Effect::None,
        "an expired arm does not count as the confirming press"
    );
    assert!(armed, "the expired press armed again");
    assert_eq!(
        confirmed,
        Effect::CancelTurn,
        "a press inside the new window confirms"
    );
    Ok(())
}

/// WHEN the owed notice was read once and its window ran out, THEN the next press is
/// the line's own again: nothing is rewritten, and the draft is the press's own.
#[test]
fn test_model_esc_spends_the_settle_notice_on_the_press_that_reads_it() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);
    key(&mut model, LoopKey::Esc);
    model.update(transcript(&["a settled row"]));
    model.message_window = Duration::ZERO;
    key(&mut model, LoopKey::Esc);
    assert_eq!(
        model.message(),
        None,
        "the notice expires on the window every neutral line has"
    );
    type_text(&mut model, "a draft");

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(
        model.message(),
        None,
        "the notice is spent: it is not written again"
    );
    assert_eq!(
        model.composer().draft(),
        "",
        "the press is the line's own Esc again"
    );
    Ok(())
}

/// WHEN the turn settles between the two presses, THEN the press is answered with the
/// notice it is owed — and asks for no cancel of a turn that is gone.
#[test]
fn test_model_esc_settled_arm_shows_the_notice() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);
    key(&mut model, LoopKey::Esc);
    model.update(transcript(&["a settled row"]));

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None, "nothing is asked for");
    assert_eq!(
        model.message(),
        Some(&StatusNote::TurnFinished),
        "the press is answered instead of silently toggling"
    );
    Ok(())
}

/// WHEN a rail is open on the running turn, THEN the first Esc folds it and only the
/// press behind it arms the cancel: one press, one thing.
#[test]
fn test_model_esc_folds_a_rail_before_it_arms_the_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a queued thought");
    model.update(frame(vec![
        tail_rail(0, "weighing the seams"),
        tail_message(1, "an answer"),
    ]));
    key(&mut model, LoopKey::CtrlT);
    key(&mut model, LoopKey::Enter);

    // -- Exec
    let folded = key(&mut model, LoopKey::Esc);
    let armed = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(folded, Effect::None);
    assert_eq!(
        model.message(),
        Some(&StatusNote::CancelArmed),
        "the fold came first, so the second press is the arm"
    );
    assert_eq!(armed, Effect::None, "an armed press asks for nothing");
    assert!(model.cancel_armed());
    Ok(())
}

/// WHEN a picker is open on the busy line, THEN Esc closes it and the cancel stays
/// unarmed: the next bare press is the one that arms.
#[test]
fn test_model_esc_closes_a_picker_without_arming_the_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy(&[]);
    model.update(LoopMsg::Open(SelectorKind::Agent));

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert!(model.selector().is_none(), "the picker closes");
    assert!(!model.cancel_armed(), "a press the picker took never arms");
    assert_eq!(model.message(), None);
    Ok(())
}

// endregion:    --- The Esc arm
