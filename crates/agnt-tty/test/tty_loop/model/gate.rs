//! The permission gate: the ask that opens it, the decision keys, the dismissals,
//! and the records that end an ask.

use agnt_kernel::{PermissionDecision, PermissionRecord, RequestId};

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::test::support::{gate_ask, key, model};

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN an ask arrives, THEN the gate opens over it and the composer keeps its
/// draft: the decision keys are the only ones that answer.
#[test]
fn test_model_gate_opens_on_an_ask() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("draft in progress");
    let ask = gate_ask("edit", true, Some("--- a\n+++ b".to_string()));

    // -- Exec
    let opened = model.update(LoopMsg::Gate(Box::new(ask)));
    let typed_at_gate = key(&mut model, LoopKey::Char('x'));

    // -- Check
    assert_eq!(opened, Effect::None);
    assert!(model.gate().is_some(), "the ask opens the gate");
    assert_eq!(typed_at_gate, Effect::None, "the card owns the keyboard");
    assert_eq!(model.composer().draft(), "draft in progress");
    Ok(())
}

/// WHEN each decision key arrives, THEN the gate answers with the record the bus
/// settles: once for allow, always for the standing grant, and deny for a
/// refusal.
#[test]
fn test_model_gate_decision_keys_settle_the_record() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (LoopKey::Char('a'), PermissionDecision::AllowOnce),
        (LoopKey::Char('A'), PermissionDecision::AllowAlways),
        (LoopKey::Char('d'), PermissionDecision::Deny),
        (LoopKey::CtrlC, PermissionDecision::Deny),
    ];

    // -- Exec & Check
    for (decision_key, expected) in cases {
        let mut model = model();
        model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));
        let effect = key(&mut model, decision_key);
        let Effect::SettleGate(record) = effect else {
            return Err(format!("{decision_key:?} must settle the gate").into());
        };
        match *record {
            PermissionRecord::Decided { decision, .. } => assert_eq!(decision, expected),
            other => return Err(format!("{other:?} is not a decision").into()),
        }
        assert!(model.gate().is_none(), "an answer closes the gate");
    }
    Ok(())
}

/// WHEN the gate is dismissed, THEN it collapses without an effect: the bus's own
/// terminal record already resolved the ask.
#[test]
fn test_model_gate_escape_collapses_without_a_settle() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None, "no decision was submitted");
    assert!(model.gate().is_none());
    Ok(())
}

/// WHEN Ctrl-C arrives at an open gate, THEN the ask settles as a refusal and the
/// block collapses, without the Esc-first detour: the gate owns the key, so the
/// loop does not stop.
#[test]
fn test_model_gate_ctrl_c_settles_deny_without_quitting() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlC);

    // -- Check
    let Effect::SettleGate(record) = effect else {
        return Err(format!("Ctrl-C must answer the ask, not return {effect:?}").into());
    };
    let PermissionRecord::Decided { decision, .. } = *record else {
        return Err("the settle must be the bus's decision record".into());
    };
    assert_eq!(
        decision,
        PermissionDecision::Deny,
        "a cancel's disposition is the timeout's"
    );
    assert!(model.gate().is_none(), "the block collapses on the answer");
    Ok(())
}

/// WHEN a record that asks nothing arrives, THEN no gate opens.
#[test]
fn test_model_gate_ignores_a_non_ask_record() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    let record = PermissionRecord::TimedOut {
        request_id: RequestId::mint(),
    };

    // -- Exec
    model.update(LoopMsg::Gate(Box::new(record)));

    // -- Check
    assert!(model.gate().is_none(), "a timeout asks nothing");
    Ok(())
}

/// WHEN the record that ends the open ask arrives, THEN the card collapses and a
/// later decision key no longer settles the ask it would have answered.
#[test]
fn test_model_gate_terminal_record_for_its_own_request_collapses() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    let ask = gate_ask("edit", false, None);
    let PermissionRecord::Requested { request_id, .. } = &ask else {
        return Err("the fixture must be an ask".into());
    };
    let request_id = request_id.clone();
    model.update(LoopMsg::Gate(Box::new(ask)));

    // -- Exec
    model.update(LoopMsg::Gate(Box::new(PermissionRecord::TimedOut {
        request_id: request_id.clone(),
    })));
    let pressed = key(&mut model, LoopKey::Char('a'));

    // -- Check
    assert!(model.gate().is_none(), "the timeout ends the ask on screen");
    assert_eq!(
        pressed,
        Effect::None,
        "a press must not settle the ask the record already ended"
    );
    assert_eq!(
        model.composer().draft(),
        "a",
        "the key reaches the prompt line instead of the dead card"
    );
    Ok(())
}

/// WHEN a record ends an ask the loop is not showing, THEN the open card stays:
/// the ask that opened after that record must still be answerable.
#[test]
fn test_model_gate_terminal_record_for_another_request_keeps_the_card() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));

    // -- Exec
    model.update(LoopMsg::Gate(Box::new(PermissionRecord::Cancelled {
        request_id: RequestId::mint(),
        rule_identity: "edit:ask".to_string(),
    })));
    let pressed = key(&mut model, LoopKey::Char('d'));

    // -- Check
    let Effect::SettleGate(record) = pressed else {
        return Err(format!("the card must survive another ask's ending, got {pressed:?}").into());
    };
    let PermissionRecord::Decided { decision, .. } = *record else {
        return Err("the answer must be the bus's decision record".into());
    };
    assert_eq!(decision, PermissionDecision::Deny);
    Ok(())
}
