use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN a prompt is handed to the TUI, THEN the run SHALL refuse it by name: the
/// TUI reads its prompts from its own input pane, so a carried prompt would be
/// dropped.
#[test]
fn test_mode_tui_require_tui_preconditions_refuses_a_handed_in_prompt() -> Result<()> {
    // -- Exec
    let refused = require_tui_preconditions(true);

    // -- Check
    let err = refused.err().ok_or("a handed-in prompt must be refused")?;
    assert!(
        err.to_string().contains("--mode tty"),
        "the refusal must name the surface that takes a prompt: {err}"
    );
    Ok(())
}
