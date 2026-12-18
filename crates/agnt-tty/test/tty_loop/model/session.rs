//! The session move through the model: what the display the session that left was
//! showing does not carry into the one that arrives, and what a running turn keeps.
//!
//! Both boundaries are the same fold — `/new`'s own message and a confirmed session
//! switch — so each row of the table is driven through both where the boundary differs.

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::report::{AttachedSession, SwitchReport};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::test::support::{
    frame, gate_ask, key, model, tail_message, tail_rail, type_text,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A loop showing everything a session can leave behind: an open card, a transient
/// line, a live tail, and a rail the user opened in it.
fn showing() -> LoopModel {
    let mut model = model();
    model.update(LoopMsg::Gate(Box::new(gate_ask("edit", false, None))));
    model.update(frame(vec![
        tail_rail(0, "weighing the seams"),
        tail_message(1, "an answer"),
    ]));
    key(&mut model, LoopKey::CtrlT);
    model.update(LoopMsg::Warning("nothing to compact".to_string()));
    model
}

/// The rows the live tail draws: the display a session leaves on the surface.
fn tail_rows(model: &LoopModel) -> Vec<String> {
    model.stream_rows(model.columns(), &LoopPaint::default(), 0)
}

/// A loop whose line a turn owns, showing that turn's own display.
fn running() -> LoopModel {
    let mut model = model();
    type_text(&mut model, "the running prompt");
    key(&mut model, LoopKey::Enter);
    model.update(frame(vec![tail_rail(0, "weighing the seams")]));
    key(&mut model, LoopKey::Esc);
    model
}

// endregion:    --- Fixtures

// region:    --- Settle

/// WHEN `/new` lands, THEN the card, the transient line, and the compaction display
/// the session that left was showing are gone: none of it crosses into the session
/// that arrives.
#[test]
fn test_model_session_start_settles_the_leaving_display() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = showing();
    assert!(model.gate().is_some(), "the card is up");
    assert!(model.message().is_some(), "the line is written");
    assert!(!tail_rows(&model).is_empty(), "the tail is live");

    // -- Exec
    let effect = model.update(LoopMsg::SessionStarted);

    // -- Check
    assert_eq!(
        effect,
        Effect::None,
        "a session move asks nothing of the world"
    );
    assert!(
        model.gate().is_none(),
        "the card answers a request the session that left owned"
    );
    assert_eq!(
        model.message(),
        None,
        "the line is the departing session's report"
    );
    assert_eq!(
        tail_rows(&model),
        Vec::<String>::new(),
        "the compaction display goes with the session that left"
    );
    Ok(())
}

/// WHEN a session switch lands, THEN the display settles exactly as `/new` settles it:
/// both boundaries are one rule.
#[test]
fn test_model_session_switch_settles_the_leaving_display() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = showing();

    // -- Exec
    let effect = model.update(LoopMsg::SwitchApplied(SwitchReport::Session(Ok(
        AttachedSession::new(Vec::new(), LoopStatus::new("test/model", None)),
    ))));

    // -- Check
    assert_eq!(effect, Effect::None);
    assert!(model.gate().is_none(), "the card does not cross");
    assert_eq!(model.message(), None, "the line does not cross");
    assert_eq!(
        tail_rows(&model),
        Vec::<String>::new(),
        "the compaction display does not cross"
    );
    Ok(())
}

/// WHEN a turn still runs on the line a session move arrives on, THEN that turn keeps
/// its own display: its live rows and its lock are its, while the surface's own line
/// and card still go with the session that left.
#[test]
fn test_model_session_move_keeps_a_running_turns_display() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = running();
    let running_rows = tail_rows(&model);
    assert!(!running_rows.is_empty(), "the turn's tail is live");

    // -- Exec
    model.update(LoopMsg::SessionStarted);

    // -- Check
    assert!(model.composer().locked(), "the turn still owns the line");
    assert_eq!(
        tail_rows(&model),
        running_rows,
        "the running turn keeps the rows it is growing"
    );
    assert_eq!(
        model.message(),
        None,
        "the status line is the surface's, so the arm does not cross"
    );
    Ok(())
}

// endregion:    --- Settle
