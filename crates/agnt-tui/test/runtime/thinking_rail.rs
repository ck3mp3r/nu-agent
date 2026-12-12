//! The thinking rail through the real surface: a bare `t` types, `Ctrl-t`
//! toggles the newest rail in place, and a click toggles the one it hits.

use super::*;

use crate::interaction::input::{TerminalEvent, TerminalKey};
use crate::state::UiPhase;
use agnt_kernel::{InferenceId, InferenceRecord, SessionRecord};

/// One settled rail, as the accepted turn publishes it.
fn settled_rail(thinking: &str, elapsed_millis: u64) -> DriveEvent {
    DriveEvent::Record(Box::new(SessionRecord::Inference(
        InferenceRecord::ReasoningSettled {
            inference: InferenceId::mint(),
            thinking: Some(thinking.to_string()),
            redacted: false,
            elapsed_millis: Some(elapsed_millis),
        },
    )))
}

/// The draft the surface holds.
fn draft(driver: &RenderLoopDriver) -> String {
    driver.coordinator().textarea.lines().join("\n")
}

/// WHEN a settled rail exists and the user presses a bare `t`, THE key TYPES
/// into the prompt and changes no rail.
#[tokio::test]
async fn bare_t_types_into_the_prompt() -> Result<()> {
    // -- Setup & Fixtures: a settled rail, the surface in insert mode.
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.advance(&[settled_rail("a thought", 1_200)]).await?;

    // -- Exec
    driver
        .advance(&[DriveEvent::Key(TerminalEvent::Key(TerminalKey::Char('t')))])
        .await?;

    // -- Check
    assert_eq!(draft(&driver), "t", "a bare letter belongs to the textarea");
    assert_eq!(driver.state().phase, UiPhase::Idle, "no turn started");
    assert!(
        !driver.state().transcript.is_reasoning_expanded(0),
        "the rail stays as it was"
    );
    Ok(())
}

/// WHEN the user presses `Ctrl-t`, THE newest rail TOGGLES inline without
/// leaving insert mode.
#[tokio::test]
async fn ctrl_t_toggles_the_rail_and_leaves_the_draft_alone() -> Result<()> {
    // -- Setup & Fixtures
    let mut driver = RenderLoopDriver::new(120, 30);
    driver.advance(&[settled_rail("a thought", 1_200)]).await?;

    // -- Exec
    driver
        .advance(&[DriveEvent::Key(TerminalEvent::Key(TerminalKey::CtrlT))])
        .await?;

    // -- Check
    assert!(
        driver.state().transcript.is_reasoning_expanded(0),
        "the rail opened in place"
    );
    assert_eq!(draft(&driver), "", "the key wrote no draft");
    Ok(())
}
