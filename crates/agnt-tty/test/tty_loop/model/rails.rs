//! The reasoning rail through the prompt line's keys: `Ctrl-t` on the current
//! rail, and the `Esc` chain that folds an open rail before it reaches the draft.
//!
//! The rail lives in the live tail the loop keeps — the entries the running turn's
//! fold still owns — and the loop names one by the fold index of its entry. A rail
//! that already scrolled into the terminal's history is not paintable, so these also
//! pin that the loop forgets it instead of toggling a row it cannot draw.

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::LoopKey;
use crate::tty_loop::test::support::{frame, key, model, tail_message, tail_rail, type_text};

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The rows the loop keeps live, plain: no terminal, no colour.
fn rows(model: &LoopModel) -> Vec<String> {
    model.stream_rows(model.columns(), &LoopPaint::default(), 0)
}

/// Whether the live tail draws `text` anywhere.
fn shows(model: &LoopModel, text: &str) -> bool {
    rows(model).iter().any(|row| row.contains(text))
}

/// The tail two rails and an answer between them: the two rails a press can fold.
fn two_rails() -> crate::tty_loop::msg::LoopMsg {
    frame(vec![
        tail_rail(0, "the first rail"),
        tail_message(1, "an answer"),
        tail_rail(2, "the second rail"),
    ])
}

// endregion:    --- Fixtures

// region:    --- Ctrl-t

/// WHEN `Ctrl-t` arrives with a thinking element, THEN its reasoning text opens
/// under the one-liner and the live tail re-flows around it.
#[test]
fn test_model_ctrl_t_opens_the_current_rail() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(frame(vec![tail_rail(0, "weighing the seams")]));
    let closed = rows(&model);

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlT);

    // -- Check
    assert_eq!(
        effect,
        Effect::None,
        "the toggle asks the world for nothing"
    );
    assert!(
        !closed.iter().any(|row| row.contains("weighing the seams")),
        "a closed rail keeps its text off the tail: {closed:?}"
    );
    assert!(
        shows(&model, "weighing the seams"),
        "the open rail draws its text: {:?}",
        rows(&model)
    );
    assert_eq!(
        rows(&model).len(),
        closed.len() + 1,
        "the tail grew by the text's rows: {:?}",
        rows(&model)
    );
    Ok(())
}

/// WHEN `Ctrl-t` arrives twice, THEN the same rail closes and the tail is the
/// one-liner again.
#[test]
fn test_model_ctrl_t_closes_the_rail_it_opened() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(frame(vec![tail_rail(0, "weighing the seams")]));
    let closed = rows(&model);
    key(&mut model, LoopKey::CtrlT);

    // -- Exec
    key(&mut model, LoopKey::CtrlT);

    // -- Check
    assert_eq!(
        rows(&model),
        closed,
        "the tail is what it was: {:?}",
        rows(&model)
    );
    Ok(())
}

/// WHEN `Ctrl-t` arrives with no thinking element, THEN nothing changes.
#[test]
fn test_model_ctrl_t_does_nothing_without_a_rail() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(frame(vec![tail_message(0, "an answer")]));
    let before = rows(&model);

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlT);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(rows(&model), before, "no rail moved: {:?}", rows(&model));
    Ok(())
}

/// WHEN two rails are in the tail, THEN `Ctrl-t` opens the newest and leaves the
/// older one closed.
#[test]
fn test_model_ctrl_t_reaches_the_newest_rail_only() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(two_rails());

    // -- Exec
    key(&mut model, LoopKey::CtrlT);

    // -- Check
    assert!(shows(&model, "the second rail"), "the newest rail opens");
    assert!(
        !shows(&model, "the first rail"),
        "the older rail keeps its one-liner: {:?}",
        rows(&model)
    );
    Ok(())
}

/// WHEN a bare `t` is typed, THEN it reaches the draft and no rail moves.
#[test]
fn test_model_bare_t_types_and_touches_no_rail() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(frame(vec![tail_rail(0, "weighing the seams")]));
    let closed = rows(&model);

    // -- Exec
    type_text(&mut model, "t");

    // -- Check
    assert_eq!(model.composer().draft(), "t", "the letter is text");
    assert_eq!(rows(&model), closed, "no rail opened: {:?}", rows(&model));
    Ok(())
}

// endregion:    --- Ctrl-t

// region:    --- Esc

/// WHEN `Esc` lands on a running turn with an open rail, THEN that rail folds and
/// the draft is left alone.
#[test]
fn test_model_esc_folds_the_open_rail_first() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a queued thought");
    model.update(frame(vec![tail_rail(0, "weighing the seams")]));
    let closed = rows(&model);
    key(&mut model, LoopKey::CtrlT);

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None, "the press asks the world for nothing");
    assert_eq!(rows(&model), closed, "the rail is back to its one-liner");
    assert_eq!(
        model.composer().draft(),
        "a queued thought",
        "the press that folded a rail never reaches the draft"
    );
    Ok(())
}

/// WHEN the tail no longer holds the rail a press would fold, THEN the rail is
/// forgotten: the press reaches the line instead of toggling a row in history.
#[test]
fn test_model_esc_forgets_a_rail_that_left_the_tail() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a queued thought");
    model.update(frame(vec![tail_rail(0, "weighing the seams")]));
    key(&mut model, LoopKey::CtrlT);
    model.update(frame(vec![tail_message(4, "the answer")]));

    // -- Exec
    key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(
        model.composer().draft(),
        "",
        "with no paintable rail the press is the line's own Esc"
    );
    Ok(())
}

/// WHEN two rails are open, THEN each press folds one, most recent first, and the
/// press after the last fold is the line's own Esc.
#[test]
fn test_model_esc_folds_one_rail_per_press_most_recent_first() -> Result<()> {
    // -- Setup & Fixtures: two rails in the tail, both opened while they were the
    // newest one — the shape a turn with three thinking calls leaves.
    let mut model = typed("a queued thought");
    model.update(frame(vec![
        tail_rail(0, "the first rail"),
        tail_message(1, "an answer"),
        tail_rail(2, "the second rail"),
    ]));
    key(&mut model, LoopKey::CtrlT);
    model.update(frame(vec![
        tail_rail(0, "the first rail"),
        tail_message(1, "an answer"),
        tail_rail(2, "the second rail"),
        tail_message(3, "another answer"),
        tail_rail(4, "the third rail"),
    ]));
    key(&mut model, LoopKey::CtrlT);
    assert!(
        shows(&model, "the second rail") && shows(&model, "the third rail"),
        "both rails are open: {:?}",
        rows(&model)
    );
    assert!(
        !shows(&model, "the first rail"),
        "the rail nobody opened keeps its one-liner: {:?}",
        rows(&model)
    );

    // -- Exec & Check: one press per rail, newest first.
    key(&mut model, LoopKey::Esc);
    assert!(
        !shows(&model, "the third rail") && shows(&model, "the second rail"),
        "the newest rail folds first: {:?}",
        rows(&model)
    );
    assert_eq!(
        model.composer().draft(),
        "a queued thought",
        "a fold keeps the draft"
    );
    key(&mut model, LoopKey::Esc);
    assert!(
        !shows(&model, "the second rail"),
        "the next rail folds on the next press: {:?}",
        rows(&model)
    );

    // -- Check: the press after the last fold is the line's own Esc.
    key(&mut model, LoopKey::Esc);
    assert_eq!(
        model.composer().draft(),
        "",
        "the last press clears the line"
    );
    Ok(())
}

// endregion:    --- Esc
