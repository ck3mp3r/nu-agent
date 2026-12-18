//! The messages that carry no key: the identity pair the mode reports, the switch
//! reports it sends back, and the warnings it narrates.

use std::time::Duration;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::LoopMsg;
use crate::tty_loop::report::SwitchReport;
use crate::tty_loop::status::{LoopStatus, StatusNote};
use crate::tty_loop::test::support::{model, transcript};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the mode posts the identity pair, THEN the model holds it and nothing is
/// asked of the executor: the status line's facts arrive as data.
#[test]
fn test_model_status_records_the_pair_the_mode_reported() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));

    // -- Exec
    let effect = model.update(LoopMsg::Status(status.clone()));

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(model.status(), &status);
    Ok(())
}

/// WHEN a model switch applied, THEN the facts move to the session now running: the
/// footer the user reads is the session that is running.
#[test]
fn test_model_status_folds_the_model_switch() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Status(LoopStatus::new(
        "before/x",
        Some("reviewer".to_string()),
    )));

    // -- Exec
    model.update(LoopMsg::SwitchApplied(SwitchReport::Model(Ok(
        LoopStatus::new("after/y", Some("reviewer".to_string())),
    ))));

    // -- Check
    assert_eq!(model.status().identity(), "after/y");
    assert_eq!(model.status().agent(), Some("reviewer"));
    Ok(())
}

/// WHEN an agent switch applied, THEN the persona fact moves and the model stays
/// where the session put it.
#[test]
fn test_model_status_folds_the_agent_switch() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Status(LoopStatus::new("anthropic/x", None)));

    // -- Exec
    model.update(LoopMsg::SwitchApplied(SwitchReport::Agent(Ok(
        LoopStatus::new("anthropic/x", Some("coder".to_string())),
    ))));

    // -- Check
    assert_eq!(model.status().identity(), "anthropic/x");
    assert_eq!(model.status().agent(), Some("coder"));
    Ok(())
}

/// WHEN a switch applied nothing, THEN every fact stays as it was: the reason it
/// failed is a transcript row, not a status line.
#[test]
fn test_model_status_keeps_the_pair_when_a_switch_applied_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    let status = LoopStatus::new("anthropic/x", Some("reviewer".to_string()));
    model.update(LoopMsg::Status(status.clone()));

    // -- Exec
    model.update(LoopMsg::SwitchApplied(SwitchReport::Model(Err(
        "the model does not fit this session".to_string(),
    ))));

    // -- Check
    assert_eq!(model.status(), &status);
    Ok(())
}

// region:    --- Warnings

/// WHEN the runtime narrates a warning, THEN it marks the status line and carries the
/// narration's own words: the sentence is the runtime's, so no drawer rewrites it.
#[test]
fn test_model_status_warning_marks_the_status_line() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    let text = "Nothing to compact: the conversation holds nothing a sweep would summarize.";

    // -- Exec
    let effect = model.update(LoopMsg::Warning(text.to_string()));

    // -- Check
    assert_eq!(effect, Effect::None, "a warning asks nothing of the world");
    assert_eq!(
        model.message(),
        Some(&StatusNote::Warning(text.to_string()))
    );
    Ok(())
}

/// WHEN the turn settles under a warning, THEN the warning stays: it is the runtime's
/// report on a session, where a neutral line is the finished turn's own.
#[test]
fn test_model_status_warning_outlives_the_turn_it_reports_on() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::Warning("nothing to compact".to_string()));

    // -- Exec
    model.update(transcript(&["a settled row"]));

    // -- Check
    assert_eq!(
        model.message(),
        Some(&StatusNote::Warning("nothing to compact".to_string())),
        "the settle spends the turn's own lines, not the runtime's"
    );
    Ok(())
}

/// WHEN a warning's own window runs out, THEN the status line clears: a footer warning
/// is transient state and nothing re-persists it.
#[test]
fn test_model_status_warning_expires_on_its_own_window() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.warning_window = Duration::ZERO;

    // -- Exec
    model.update(LoopMsg::Warning("nothing to compact".to_string()));

    // -- Check
    assert_eq!(
        model.message(),
        None,
        "the warning's window is the one it lives for"
    );
    Ok(())
}
