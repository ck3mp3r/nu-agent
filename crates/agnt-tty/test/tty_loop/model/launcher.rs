//! The launcher: the `Ctrl-P` press, the action rows it opens, the command each row
//! serves, and the draft the block leaves alone.

use crate::tty_loop::effect::{Effect, Selection, SelectionAsk};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::test::support::{key, model, type_text};

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN `Ctrl-P` arrives with nothing open, THEN the launcher opens over the palette's
/// ten actions, in its order, with a query of its own.
#[test]
fn test_model_launcher_ctrl_p_opens_the_action_rows() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlP);

    // -- Check
    let selector = model.selector().ok_or("the launcher should be open")?;
    assert_eq!(effect, Effect::None);
    assert_eq!(selector.kind(), SelectorKind::Launcher);
    assert_eq!(selector.query(), "");
    assert_eq!(
        selector
            .filtered()
            .iter()
            .map(|row| (row.label.as_str(), row.submission()))
            .collect::<Vec<_>>(),
        vec![
            ("Help", "/help"),
            ("Status", "/status"),
            ("MCPs", "/mcp"),
            ("Skills", "/skills"),
            ("Plugins", "/plugins"),
            ("Models", "/models"),
            ("Agents", "/agent"),
            ("Sessions", "/session"),
            ("Theme", "/theme"),
            ("Tools", "/tools"),
        ],
        "each action draws its own words and serves the command its slash row carries"
    );
    Ok(())
}

/// WHEN `Ctrl-P` arrives over a draft, THEN the launcher takes the keys and the line keeps
/// the text it held: the launcher's query is not the draft.
#[test]
fn test_model_launcher_leaves_the_draft_where_it_is() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a prompt");

    // -- Exec
    key(&mut model, LoopKey::CtrlP);
    type_text(&mut model, "he");

    // -- Check
    let selector = model.selector().ok_or("the launcher should be open")?;
    assert_eq!(selector.query(), "he", "a typed letter narrows the rows");
    assert_eq!(
        selector
            .filtered()
            .iter()
            .map(|row| row.label.as_str())
            .collect::<Vec<_>>(),
        vec!["Help", "Theme"],
        "the subsequence filter leaves the actions `he` matches"
    );
    assert_eq!(
        model.composer().draft(),
        "a prompt",
        "the draft the launcher was opened over is untouched"
    );
    Ok(())
}

/// WHEN a launcher row is confirmed, THEN the loop hands over the command the action serves
/// and the block closes, leaving the draft as it was.
#[test]
fn test_model_launcher_enter_routes_the_action() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a prompt");
    key(&mut model, LoopKey::CtrlP);
    key(&mut model, LoopKey::Down);

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    let Effect::Select(selection) = effect else {
        return Err(format!("a confirmed action leaves as a selection, not {effect:?}").into());
    };
    assert_eq!(
        selection,
        Selection {
            kind: SelectorKind::Launcher,
            label: "/status".to_string(),
        },
        "the second row is Status, and its line is the slash command it serves"
    );
    assert!(
        matches!(selection.ask(), SelectionAsk::Command { text } if text == "/status"),
        "the same handler the `/status` route carries answers the action"
    );
    assert!(model.selector().is_none(), "a confirmed action closes it");
    assert_eq!(model.composer().draft(), "a prompt");
    Ok(())
}

/// WHEN `Esc` closes the launcher, THEN the composer returns with the draft it was opened
/// over — the launcher's query never became the line.
#[test]
fn test_model_launcher_escape_closes_and_keeps_the_draft() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a prompt");
    key(&mut model, LoopKey::CtrlP);

    // -- Exec
    let effect = key(&mut model, LoopKey::Esc);

    // -- Check
    assert_eq!(effect, Effect::None);
    assert!(model.selector().is_none(), "Escape closes the launcher");
    assert_eq!(model.composer().draft(), "a prompt");
    Ok(())
}

/// WHEN a launcher action opens a picker, THEN the pool comes up over the draft the line
/// still holds: closing it with `Esc` gives the same text back.
#[test]
fn test_model_launcher_picker_keeps_the_draft() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("a prompt");
    key(&mut model, LoopKey::CtrlP);
    for _ in 0..5 {
        key(&mut model, LoopKey::Down);
    }

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);
    model.update(LoopMsg::Open(SelectorKind::Model));
    key(&mut model, LoopKey::Esc);

    // -- Check
    assert!(
        matches!(&effect, Effect::Select(selection) if selection.label == "/models"),
        "the sixth row is Models and it serves `/models`: {effect:?}"
    );
    assert!(model.selector().is_none(), "Escape closes the picker");
    assert_eq!(
        model.composer().draft(),
        "a prompt",
        "a pool opened from the launcher leaves the draft alone"
    );
    Ok(())
}

/// WHEN `Ctrl-P` reaches the open launcher, THEN it moves the highlight up and leaves the
/// block open: the TUI's picker lens consumes the key before its toggle ever sees it.
#[test]
fn test_model_launcher_ctrl_p_moves_the_highlight_up() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    key(&mut model, LoopKey::CtrlP);
    key(&mut model, LoopKey::Down);
    key(&mut model, LoopKey::Down);

    // -- Exec
    let effect = key(&mut model, LoopKey::CtrlP);

    // -- Check
    let selector = model.selector().ok_or("the launcher stays open")?;
    assert_eq!(effect, Effect::None);
    assert_eq!(
        selector.chosen().map(|row| row.label.as_str()),
        Some("Status"),
        "the press walked the highlight one row up"
    );
    Ok(())
}
