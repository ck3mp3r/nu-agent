//! The slash palette: the trigger, the row a choice names, the picker a command
//! opens, the bound its highlight keeps, the close when the trigger goes, and the
//! argument a typed command carries.

use agnt_runtime::protocol::slash::{SLASH_COMMAND_ORDER, SlashCommand};

use crate::tty_loop::effect::{Effect, Selection};
use crate::tty_loop::msg::LoopKey;
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::test::support::{key, model, type_text};

use super::support::typed;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the draft starts with `/`, THEN the palette opens over the host's
/// commands with the draft behind the slash as its query.
#[test]
fn test_model_palette_opens_on_the_slash_trigger() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    type_text(&mut model, "/mo");

    // -- Check
    let selector = model.selector().ok_or("the palette should be open")?;
    assert_eq!(selector.query(), "mo");
    assert_eq!(
        selector
            .filtered()
            .iter()
            .map(|row| row.label.as_str())
            .collect::<Vec<_>>(),
        vec!["/models"],
        "the subsequence filter leaves the rows `mo` matches in order"
    );
    Ok(())
}

/// WHEN the palette's Enter arrives on a command that runs itself, THEN the row is
/// chosen and the loop answers with the kind and the label the user saw.
#[test]
fn test_model_palette_enter_chooses_the_highlighted_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("/mcp");

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::Palette,
            label: "/mcp".to_string(),
        })
    );
    assert!(model.selector().is_none(), "a choice closes the palette");
    assert_eq!(model.composer().draft(), "");
    Ok(())
}

/// WHEN the palette's Enter lands on a command that opens a picker, THEN the loop
/// answers with the open it asks for and the palette closes: the pool is the
/// loop's own data, so the open is a message of its own.
#[test]
fn test_model_palette_enter_opens_the_command_picker() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();

    // -- Exec
    type_text(&mut model, "/models");
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(effect, Effect::Open(SelectorKind::Model));
    assert!(
        model.selector().is_none(),
        "the palette hands the line over"
    );
    Ok(())
}

/// WHEN the palette navigates, THEN the highlight stays inside the rows the
/// query leaves, and Escape closes it with the draft dropped.
#[test]
fn test_model_palette_navigation_stays_in_bounds_and_escape_closes() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("/");

    // -- Exec
    key(&mut model, LoopKey::Up);
    let first = model
        .selector()
        .ok_or("open")?
        .chosen()
        .map(|row| row.label.clone());
    for _ in 0..20 {
        key(&mut model, LoopKey::Down);
    }
    let last = model
        .selector()
        .ok_or("open")?
        .chosen()
        .map(|row| row.label.clone());
    let closed = key(&mut model, LoopKey::Esc);

    // -- Check
    let first_command = SLASH_COMMAND_ORDER.first().map(SlashCommand::label);
    assert_eq!(
        first.as_deref(),
        first_command,
        "Up at the first row stays there"
    );
    assert_eq!(
        last.as_deref(),
        SLASH_COMMAND_ORDER.last().map(SlashCommand::label),
        "Down stops on the last of the host's commands"
    );
    assert_eq!(closed, Effect::None);
    assert!(model.selector().is_none(), "Escape dismisses the palette");
    assert_eq!(model.composer().draft(), "", "dismissal drops the draft");
    Ok(())
}

/// WHEN the user submits `/session <id>`, THEN the switch the argument names is
/// the submission: the palette's query carries the argument, no row's label does,
/// and the line answers with the session the argument names instead of clearing.
#[test]
fn test_model_palette_session_argument_switches_to_the_named_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("/session sess-7");

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::Session,
            label: "sess-7".to_string(),
        }),
        "the argument names the session, and the picker is not in the way"
    );
    assert!(
        model.selector().is_none(),
        "the submission closes the palette"
    );
    assert_eq!(model.composer().draft(), "");
    Ok(())
}

/// WHEN the user submits a command with an argument this surface cannot apply,
/// THEN the draft leaves as the line the palette does not run: the row it paints
/// states what the submission did, so nothing clears in silence.
#[test]
fn test_model_palette_unapplied_argument_states_the_submission() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("/theme dark");

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::Palette,
            label: "/theme dark".to_string(),
        }),
        "the submission is answered from the draft, not dropped"
    );
    assert!(
        model.selector().is_none(),
        "the submission closes the palette"
    );
    assert_eq!(model.composer().draft(), "");
    Ok(())
}

/// WHEN the palette's query leaves no row at all, THEN the draft is still the
/// submission: a confirmed line that matches no command is stated, not cleared.
#[test]
fn test_model_palette_query_without_a_row_states_the_submission() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("/nonesuch");

    // -- Exec
    let effect = key(&mut model, LoopKey::Enter);

    // -- Check
    assert_eq!(
        effect,
        Effect::Select(Selection {
            kind: SelectorKind::Palette,
            label: "/nonesuch".to_string(),
        })
    );
    assert!(
        model.selector().is_none(),
        "the submission closes the palette"
    );
    Ok(())
}

/// WHEN the draft stops being a slash command, THEN the palette closes and the
/// prompt line takes the keys again.
#[test]
fn test_model_palette_closes_when_the_trigger_is_gone() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = typed("/m");

    // -- Exec
    key(&mut model, LoopKey::Backspace);
    key(&mut model, LoopKey::Backspace);

    // -- Check
    assert!(model.selector().is_none(), "an empty draft is no command");
    assert_eq!(model.composer().draft(), "");
    Ok(())
}
