//! The deferred applies through the model: which submissions a running turn holds
//! back, what the status line says while they wait, and the proof that a second one
//! does not drop the first.
//!
//! The submission is handed over either way — the mode's select order is the queue, so
//! it applies the moment the turn finishes — and what the loop keeps is the note that
//! names the wait (:952).

use crate::tty_loop::effect::{Effect, Selection};
use crate::tty_loop::model::LoopModel;
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::status::{Deferred, StatusNote};
use crate::tty_loop::test::support::{key, model_over_catalogs, transcript, type_text};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// A loop whose line a turn owns.
fn busy() -> LoopModel {
    let mut model = model_over_catalogs();
    type_text(&mut model, "the running prompt");
    key(&mut model, LoopKey::Enter);
    model
}

/// A submission as a selection: the pool it came from and the label it wrote back.
fn selection(kind: SelectorKind, label: &str) -> Effect {
    Effect::Select(Selection {
        kind,
        label: label.to_string(),
    })
}

/// Submit `text` as a line of its own.
fn submit(model: &mut LoopModel, text: &str) -> Effect {
    type_text(model, text);
    key(model, LoopKey::Enter)
}

/// The note the status line carries, if one is live.
fn note(model: &LoopModel) -> Option<Deferred> {
    match model.message() {
        Some(StatusNote::Deferred(deferred)) => Some(*deferred),
        _ => None,
    }
}

// endregion:    --- Fixtures

// region:    --- The three

/// WHEN `/new` arrives while a turn runs, THEN the submission leaves for the mode and
/// the status line says it applies after that turn finishes.
#[test]
fn test_model_deferred_new_announces_the_wait() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy();

    // -- Exec
    let effect = submit(&mut model, "/new");

    // -- Check
    assert_eq!(effect, selection(SelectorKind::Palette, "/new"));
    assert_eq!(note(&model), Some(Deferred::New));
    Ok(())
}

/// WHEN a model row is confirmed while a turn runs, THEN the switch leaves for the mode
/// and the status line says it waits.
#[test]
fn test_model_deferred_model_switch_announces_the_wait() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy();
    model.update(LoopMsg::Open(SelectorKind::Model));
    key(&mut model, LoopKey::Enter);

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        selection(SelectorKind::ModelLevel, "anthropic/claude-sonnet-4")
    );
    assert_eq!(note(&model), Some(Deferred::Model));
    Ok(())
}

/// WHEN a persona row is confirmed while a turn runs, THEN the switch leaves for the
/// mode and the status line says it waits.
#[test]
fn test_model_deferred_agent_switch_announces_the_wait() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy();
    model.update(LoopMsg::Open(SelectorKind::Agent));

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(effect, selection(SelectorKind::Agent, "reviewer"));
    assert_eq!(note(&model), Some(Deferred::Agent));
    Ok(())
}

/// WHEN the line is idle, THEN nothing waits: the submission applies as it always did
/// and no note is written for it.
#[test]
fn test_model_submission_on_an_idle_line_writes_no_note() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();

    // -- Exec
    let effect = submit(&mut model, "/new");

    // -- Check
    assert_eq!(effect, selection(SelectorKind::Palette, "/new"));
    assert_eq!(model.message(), None);
    Ok(())
}

/// WHEN a session switch or a theme is submitted while a turn runs, THEN no note is
/// written: the three the documentation names are the three that wait, and a switch the
/// running turn does not resolve against applies on the spot.
#[test]
fn test_model_other_submissions_while_busy_write_no_note() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy();

    // -- Exec
    let switched = submit(&mut model, "/session sess-7");
    model.update(LoopMsg::Open(SelectorKind::Theme));
    let themed = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(switched, selection(SelectorKind::Session, "sess-7"));
    assert_eq!(
        themed,
        selection(
            SelectorKind::Theme,
            agnt_render::ThemeName::CatppuccinMocha.kebab_name()
        )
    );
    assert_eq!(model.message(), None, "neither of the two waits");
    Ok(())
}

// endregion:    --- The three

// region:    --- Hand-over

/// WHEN a second deferrable submission arrives, THEN the first is not dropped: both
/// leave for the mode, in the order they were confirmed, and the line names the newest
/// wait.
#[test]
fn test_model_a_second_deferral_does_not_drop_the_first() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy();

    // -- Exec
    let first = submit(&mut model, "/new");
    model.update(LoopMsg::Open(SelectorKind::Agent));
    let second = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        first,
        selection(SelectorKind::Palette, "/new"),
        "the first submission reaches the mode"
    );
    assert_eq!(
        second,
        selection(SelectorKind::Agent, "reviewer"),
        "and the second is not dropped by it"
    );
    assert_eq!(
        note(&model),
        Some(Deferred::Agent),
        "one status line carries the newest wait"
    );
    Ok(())
}

/// WHEN the turn settles, THEN the note it named is spent: the apply follows the
/// settle, and a line about a turn that is over would be read as the next one's.
#[test]
fn test_model_the_settle_spends_the_deferral_note() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = busy();
    submit(&mut model, "/new");

    // -- Exec
    model.update(transcript(&["a settled row"]));

    // -- Check
    assert_eq!(model.message(), None);
    Ok(())
}

// endregion:    --- Hand-over
