//! The session's model slot: pending at `session/new`, filled at the first turn.
//!
//! ACP is a second composition root, and it composes like the CLI: the shared
//! model slot starts pending and the compactor shares that slot's cell, so a new
//! session builds no model and creates no provider client — for Copilot with
//! OAuth, a network round trip — before its first turn.

use crate::session::AcpSession;

use super::*;

/// The model the fixture's active config names.
const CONFIGURED_MODEL: &str = "llama3";

/// The model the session's compactor holds, `None` while the shared cell is
/// empty.
///
/// The compactor shares the runtime's model slot, so the cell it reads is the
/// one the first turn fills: an empty cell here is the slot the session has not
/// built into yet.
async fn held_model_id(session: &AcpSession) -> Result<Option<String>> {
    let runtime = session.runtime().lock().await;
    Ok(runtime
        .compaction()
        .model()
        .and_then(|model| model.id().map(str::to_string)))
}

/// WHEN a session opens, THEN it SHALL hold no model: `session/new` builds
/// nothing into the shared slot.
#[tokio::test]
async fn test_session_manager_new_session_builds_no_model() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let manager = manager(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;

    // -- Exec
    let session_id = manager.new_session(cwd, Vec::new()).await?;

    // -- Check
    let session = manager
        .get_session(&session_id)
        .ok_or("the session must exist")?;
    let held = held_model_id(&session).await?;
    assert!(
        held.is_none(),
        "a new session builds no model; the shared slot starts pending: {held:?}"
    );
    Ok(())
}

/// WHEN the first turn runs, THEN THE turn path SHALL build the model the
/// active config names and the turn SHALL complete on it.
#[tokio::test]
async fn test_session_manager_first_prompt_builds_the_model() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let manager = manager(temp.path()).await?;
    let cwd = session_cwd(temp.path(), "session-cwd")?;
    let session_id = manager.new_session(cwd, Vec::new()).await?;
    let sink = RecordingSink::default();

    // -- Exec
    let stop_reason = manager
        .prompt(&session_id, "hello".to_string(), &sink)
        .await?;

    // -- Check
    assert_eq!(
        stop_reason,
        StopReason::EndTurn,
        "the first turn completes on the model it built"
    );
    let session = manager
        .get_session(&session_id)
        .ok_or("the session must exist")?;
    let held = held_model_id(&session).await?;
    assert_eq!(
        held,
        Some(CONFIGURED_MODEL.to_string()),
        "the first turn builds the model the active config names"
    );
    Ok(())
}
