use crate::tty_loop::report::{AttachedSession, SwitchReport};
use crate::tty_loop::status::LoopStatus;
use crate::tty_loop::view::{view_command_unrun, view_switch_report};

use super::support::paint;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a confirmed command has no runner in this surface, THEN the row names the
/// command: a cleared line is never the answer.
#[test]
fn test_view_command_unrun_names_the_command() -> Result<()> {
    // -- Exec
    let row = view_command_unrun("/compact", &paint());

    // -- Check
    assert_eq!(row, "/compact is not run by this surface");
    Ok(())
}

/// WHEN a model switch applied, THEN no row is painted: the status line under the
/// composer names the model, and a row repeating it is noise.
#[test]
fn test_view_switch_report_paints_no_row_for_the_applied_model() -> Result<()> {
    // -- Setup & Fixtures
    let report = SwitchReport::Model(Ok(LoopStatus::new("anthropic/claude-sonnet-4", None)));

    // -- Exec
    let rows = view_switch_report(&report, &paint());

    // -- Check
    assert!(
        rows.is_empty(),
        "the applied model switch paints nothing: {rows:?}"
    );
    Ok(())
}

/// WHEN an agent switch applied, THEN no row is painted: the persona is the status
/// line's, and the picker's confirmed row already left the effect the user sees.
#[test]
fn test_view_switch_report_paints_no_row_for_the_applied_agent() -> Result<()> {
    // -- Setup & Fixtures
    let report = SwitchReport::Agent(Ok(LoopStatus::new(
        "anthropic/x",
        Some("reviewer".to_string()),
    )));

    // -- Exec
    let rows = view_switch_report(&report, &paint());

    // -- Check
    assert!(
        rows.is_empty(),
        "the applied agent switch paints nothing: {rows:?}"
    );
    Ok(())
}

/// WHEN a switch applied nothing, THEN the row names the reason: a confirmed row
/// never clears in silence.
#[test]
fn test_view_switch_report_names_the_failure_reason() -> Result<()> {
    // -- Setup & Fixtures
    let report = SwitchReport::Model(Err("the model does not fit this session".to_string()));

    // -- Exec
    let rows = view_switch_report(&report, &paint());

    // -- Check
    assert_eq!(
        rows,
        vec!["[model] switched nothing: the model does not fit this session"]
    );
    Ok(())
}

/// WHEN a theme switch applied, THEN no row paints: the colors the frame is drawn in
/// are the confirmation, and a row naming the theme is noise.
#[test]
fn test_view_switch_report_paints_no_row_for_the_applied_theme() -> Result<()> {
    // -- Setup & Fixtures
    let report = SwitchReport::Theme(Ok(agnt_render::ThemeName::CatppuccinFrappe));

    // -- Exec
    let rows = view_switch_report(&report, &paint());

    // -- Check
    assert_eq!(rows, Vec::<String>::new());
    Ok(())
}

/// WHEN a theme apply was refused, THEN the row names the reason: a confirmed row
/// never clears in silence.
#[test]
fn test_view_switch_report_names_the_theme_refusal() -> Result<()> {
    // -- Setup & Fixtures
    let report = SwitchReport::Theme(Err("unknown theme 'midnight'".to_string()));

    // -- Exec
    let rows = view_switch_report(&report, &paint());

    // -- Check
    assert_eq!(
        rows,
        vec!["[theme] switched nothing: unknown theme 'midnight'"]
    );
    Ok(())
}

/// WHEN a session switch attached, THEN the rows are the transcript itself: the
/// user reads what they are now talking into, and no row invents a name for it.
#[test]
fn test_view_switch_report_paints_the_attached_session_transcript() -> Result<()> {
    // -- Setup & Fixtures
    let report = SwitchReport::Session(Ok(AttachedSession::new(
        vec!["╎ the plan".to_string(), "the answer".to_string()],
        LoopStatus::new("anthropic/x", None),
    )));

    // -- Exec
    let rows = view_switch_report(&report, &paint());

    // -- Check
    assert_eq!(rows, vec!["╎ the plan", "the answer"]);
    Ok(())
}
