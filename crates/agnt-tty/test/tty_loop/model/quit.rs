//! The Ctrl-C quit confirmation: the arm, the confirming press, the window, and
//! the presses that take the key before the arm does.
//!
//! Each test is one row of the chain the TUI's guard defines: a gate answers the
//! key, then a selector, then an armed confirmation, then the draft, and only a
//! press nothing else claimed arms.

use std::time::Duration;

use agnt_kernel::PermissionDecision;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::test::support::{gate_ask, key, model, type_text};

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Arm

/// WHEN Ctrl-C arrives on an empty line with nothing open, THEN the loop arms the
/// confirmation and draws its hint: nothing quits on the first press.
#[test]
fn test_model_ctrl_c_arms_the_confirmation() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlC);

    // -- Check
    assert_eq!(effect, Effect::None, "the first press only arms");
    assert!(
        model.quit_confirmation_armed(),
        "the arm is what the next press reads"
    );
    Ok(())
}

/// WHEN Ctrl-C arrives a second time within the window, THEN the session quits and
/// the arm is gone.
#[test]
fn test_model_ctrl_c_quits_on_the_confirming_press() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    key(&mut model, LoopKey::CtrlC);

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlC);

    // -- Check
    assert_eq!(effect, Effect::Quit);
    assert!(
        !model.quit_confirmation_armed(),
        "the arm leaves with the press that used it"
    );
    Ok(())
}

/// WHEN the window an arm was given ran out before the next Ctrl-C, THEN that press
/// does not quit: it arms again, and a press inside the new window does quit.
#[test]
fn test_model_ctrl_c_rearms_after_the_window_expired() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.quit_confirm_window = Duration::ZERO;
    key(&mut model, LoopKey::CtrlC);

    // -- Exec
    let expired = key(&mut model, LoopKey::CtrlC);
    model.quit_confirm_window = Duration::from_secs(5);
    let confirmed = key(&mut model, LoopKey::CtrlC);

    // -- Check
    assert_eq!(
        expired,
        Effect::None,
        "an expired arm does not count as the confirming press"
    );
    assert_eq!(
        confirmed,
        Effect::Quit,
        "the expired press armed again, so the next one confirms"
    );
    Ok(())
}

// endregion: --- Arm

// region:    --- The surfaces before the arm

/// WHEN Ctrl-C arrives at an open gate, THEN the ask settles as a refusal and the
/// session keeps running — press arm or not: the gate owns the key.
#[test]
fn test_model_ctrl_c_settles_the_gate_at_any_arm_state() -> Result<()> {
    // -- Setup & Fixtures
    let mut armed = model();
    key(&mut armed, LoopKey::CtrlC);
    let mut fresh = model();

    // -- Exec & Check
    for model in [&mut armed, &mut fresh] {
        model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));
        let effect = key(model, LoopKey::CtrlC);
        let Effect::SettleGate(record) = effect else {
            return Err(format!("the gate answers Ctrl-C, not {effect:?}").into());
        };
        let agnt_kernel::PermissionRecord::Decided { decision, .. } = *record else {
            return Err("the settle must be the bus's decision record".into());
        };
        assert_eq!(decision, PermissionDecision::Deny);
        assert!(model.gate().is_none(), "the block collapses on the answer");
    }
    Ok(())
}

/// WHEN Ctrl-C arrives while a picker is open, THEN the picker closes and nothing
/// arms: the arm is only a press on the bare prompt line.
#[test]
fn test_model_ctrl_c_closes_the_selector_without_arming() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Open(SelectorKind::Agent));

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlC);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert!(model.selector().is_none(), "the picker closes");
    assert!(
        !model.quit_confirmation_armed(),
        "a press the picker took never arms"
    );
    Ok(())
}

/// WHEN Ctrl-C arrives on a non-empty draft, THEN the draft clears and nothing
/// arms — and the prompts queued behind a running turn stay where they are.
#[test]
fn test_model_ctrl_c_clears_the_draft_and_keeps_the_queue() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("first");
    key(&mut model, LoopKey::Enter);
    type_text(&mut model, "second");
    key(&mut model, LoopKey::Enter);
    type_text(&mut model, "a draft");

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlC);

    // -- Check
    assert_eq!(effect, Effect::None, "a draft press only clears the line");
    assert_eq!(model.composer().draft(), "");
    assert!(!model.quit_confirmation_armed(), "nothing arms");
    assert_eq!(
        model
            .composer()
            .queue()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        vec!["second"],
        "the queued prompt is not a draft and is not touched"
    );
    Ok(())
}

// endregion:    --- The surfaces before the arm

// region:    --- Disarm cadence

/// WHEN any other key arrives while the confirmation is armed, THEN the arm clears
/// and the key reaches the prompt line as usual.
#[test]
fn test_model_other_key_disarms_the_confirmation() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    key(&mut model, LoopKey::CtrlC);

    // -- Exec
    key(&mut model, LoopKey::Char('x'));

    // -- Check
    assert!(
        !model.quit_confirmation_armed(),
        "a typed key takes the arm with it"
    );
    assert_eq!(model.composer().draft(), "x", "the key still lands");
    Ok(())
}

/// WHEN a paste arrives while the confirmation is armed, THEN the arm clears and
/// the text lands on the prompt line.
#[test]
fn test_model_paste_disarms_the_confirmation() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    key(&mut model, LoopKey::CtrlC);

    // -- Exec
    model.update(LoopMsg::Paste("pasted".to_string()));

    // -- Check
    assert!(!model.quit_confirmation_armed());
    assert_eq!(model.composer().draft(), "pasted");
    Ok(())
}

/// WHEN the terminal resizes while the confirmation is armed, THEN the arm holds:
/// a reflow is not a key the user pressed.
#[test]
fn test_model_resize_leaves_the_confirmation_armed() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    key(&mut model, LoopKey::CtrlC);

    // -- Exec
    model.update(LoopMsg::Resize {
        columns: 80,
        rows: 24,
    });

    // -- Check
    assert!(
        model.quit_confirmation_armed(),
        "a resize changes the width, not the arm"
    );
    Ok(())
}

// endregion:    --- Disarm cadence
