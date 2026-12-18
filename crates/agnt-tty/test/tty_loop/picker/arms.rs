//! What the picker's arms do with the pools: the open, the query, the two-step
//! level flow, and the selection each confirm leaves.

use crate::tty_loop::effect::{Effect, Selection};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::selector::SelectorKind;

use super::super::support::{key, model, model_over_catalogs, type_text};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the loop opens a picker, THEN it draws the pool the kind names, and every
/// kind opens: a pool this mode holds no data for is empty rather than absent.
#[test]
fn test_model_open_opens_the_kinds_pool() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (
            SelectorKind::Model,
            vec!["anthropic/claude-sonnet-4", "openai/gpt-5"],
        ),
        (SelectorKind::Agent, vec!["reviewer"]),
        (SelectorKind::Session, vec!["sess-7"]),
        (SelectorKind::ModelLevel, Vec::new()),
        (SelectorKind::Theme, vec!["catppuccin-mocha", "nord"]),
    ];

    // -- Exec & Check
    for (kind, expected) in cases {
        let mut model = model_over_catalogs();
        let opened = model.update(LoopMsg::Open(kind));
        let selector = model.selector().ok_or("the picker should be open")?;
        assert_eq!(opened, Effect::None);
        assert_eq!(selector.kind(), kind);
        assert_eq!(
            selector
                .filtered()
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            expected,
            "{kind:?} opens over its own catalog"
        );
    }
    Ok(())
}

/// WHEN the picker takes a query, THEN the pool narrows to the rows it matches
/// and the composer keeps its draft.
#[test]
fn test_model_picker_filters_over_its_pool() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();
    model.update(LoopMsg::Open(SelectorKind::Model));

    // -- Exec
    type_text(&mut model, "gpt");

    // -- Check
    let selector = model.selector().ok_or("the picker should be open")?;
    assert_eq!(selector.query(), "gpt");
    assert_eq!(
        selector
            .filtered()
            .iter()
            .map(|row| row.label.as_str())
            .collect::<Vec<_>>(),
        vec!["openai/gpt-5"]
    );
    assert_eq!(
        model.composer().draft(),
        "",
        "the composer is not the query"
    );
    Ok(())
}

/// WHEN a row that lists no level is chosen, THEN the selection is that model's
/// own identity and the picker closes.
#[test]
fn test_model_picker_chooses_a_modelless_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();
    model.update(LoopMsg::Open(SelectorKind::Model));
    type_text(&mut model, "gpt");

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::Model,
            label: "openai/gpt-5".to_string(),
        })
    );
    assert!(
        model.selector().is_none(),
        "a confirmed row closes the picker"
    );
    Ok(())
}

/// WHEN a row that lists levels is chosen, THEN the same picker restarts over that
/// model's levels, Default first, and the level's confirm returns the model and
/// level as one identity.
#[test]
fn test_model_picker_two_steps_through_the_levels() -> Result<()> {
    // -- Setup & Fixtures
    let identity = "anthropic/claude-sonnet-4";
    let mut model = model_over_catalogs();
    model.update(LoopMsg::Open(SelectorKind::Model));

    // -- Exec
    let stepped = key(&mut model, LoopKey::Enter);
    let levels = model
        .selector()
        .ok_or("the level picker should be open")?
        .filtered()
        .iter()
        .map(|row| row.label.clone())
        .collect::<Vec<_>>();
    let default = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(stepped, Effect::None, "the second step is not a selection");
    assert_eq!(
        levels,
        vec![
            identity.to_string(),
            format!("{identity}#low"),
            format!("{identity}#high"),
        ],
        "Default, then the levels the row lists"
    );
    assert_eq!(
        default,
        Effect::Select(Selection {
            kind: SelectorKind::ModelLevel,
            label: identity.to_string(),
        })
    );
    assert!(model.selector().is_none());
    Ok(())
}

/// WHEN the level step is open and `Esc` arrives, THEN the picker returns to the model
/// list with the row it was taken from still highlighted — the step back the TUI
/// documents — and only the press after it closes the picker.
#[test]
fn test_model_picker_escape_steps_back_to_the_model_list() -> Result<()> {
    // -- Setup & Fixtures
    let identity = "anthropic/claude-sonnet-4";
    let mut model = model_over_catalogs();
    model.update(LoopMsg::Open(SelectorKind::Model));
    key(&mut model, LoopKey::Enter);

    // -- Exec
    let stepped = key(&mut model, LoopKey::Esc);
    let kept = model.selector().map(|selector| {
        (
            selector.kind(),
            selector.chosen().map(|row| row.label.clone()),
        )
    });
    let closed = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(stepped, Effect::None);
    assert_eq!(
        kept,
        Some((SelectorKind::Model, Some(identity.to_string()))),
        "the model list comes back with its row still highlighted"
    );
    assert_eq!(closed, Effect::None);
    assert!(
        model.selector().is_none(),
        "a picker the line opened closes on `Esc`"
    );
    Ok(())
}

/// WHEN a level row is chosen, THEN the selection is the identity that level
/// names: the string the runtime's switch parses back.
#[test]
fn test_model_level_choice_carries_the_level() -> Result<()> {
    // -- Setup & Fixtures
    let identity = "anthropic/claude-sonnet-4";
    let mut model = model_over_catalogs();
    model.update(LoopMsg::Open(SelectorKind::Model));
    key(&mut model, LoopKey::Enter);

    // -- Exec
    key(&mut model, LoopKey::Down);
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::ModelLevel,
            label: format!("{identity}#low"),
        })
    );
    Ok(())
}

/// WHEN a theme row is chosen, THEN the submission leaves as the theme it names: a
/// surface preference the mode applies, never a worker command.
#[test]
fn test_model_theme_picker_chooses_the_named_theme() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model_over_catalogs();
    model.update(LoopMsg::Open(SelectorKind::Theme));

    // -- Exec
    key(&mut model, LoopKey::Down);
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::Theme,
            label: "nord".to_string(),
        })
    );
    assert!(
        model.selector().is_none(),
        "a confirmed row closes the picker"
    );
    Ok(())
}

/// WHEN the catalogs hold nothing for a kind, THEN the picker still opens with an
/// empty pool: the kind is a picker this mode has no data for, not a dead one.
#[test]
fn test_model_open_reports_an_empty_pool() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    model.update(LoopMsg::Open(SelectorKind::Agent));

    // -- Check
    let selector = model.selector().ok_or("the picker still opens")?;
    assert_eq!(
        selector.kind(),
        SelectorKind::Agent,
        "the picker is the kind that was asked for"
    );
    assert!(selector.filtered().is_empty(), "no agent was cataloged");
    Ok(())
}
