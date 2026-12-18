use super::super::harness::*;
use super::super::*;
use super::*;

use agnt_kernel::SessionRecord;

use crate::session::management::SessionPersistence;
use crate::session::prefix::dir_prefix;

#[tokio::test]
async fn load_session_hydrates_an_exact_match() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    seed_session(
        &fixture,
        "test-session",
        &[crate::types::Message::user("persisted prompt")],
    )
    .await?;

    // -- Exec
    let transcript = fixture
        .runtime
        .load_session("test-session")
        .await
        .map_err(|e| format!("load_session should succeed: {e}"))?;

    // -- Check
    assert_eq!(fixture.runtime.current_session_id(), Some("test-session"));
    assert_eq!(transcript.len(), 2, "the prompt and its turn must hydrate");
    let prompt = transcript
        .iter()
        .find_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt),
            _ => None,
        })
        .ok_or("the persisted message must hydrate")?;
    assert_eq!(prompt.text, "persisted prompt");
    Ok(())
}

#[tokio::test]
async fn load_session_resolves_a_suffix_match() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    seed_session(
        &fixture,
        "prefix-abc123",
        &[crate::types::Message::user("suffix match")],
    )
    .await?;

    // -- Exec
    let transcript = fixture
        .runtime
        .load_session("abc123")
        .await
        .map_err(|e| format!("suffix load_session should succeed: {e}"))?;

    // -- Check
    assert_eq!(fixture.runtime.current_session_id(), Some("prefix-abc123"));
    let prompt = transcript
        .iter()
        .find_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt),
            _ => None,
        })
        .ok_or("the persisted message must hydrate")?;
    assert_eq!(prompt.text, "suffix match");
    Ok(())
}

#[tokio::test]
async fn load_session_reports_an_unknown_id() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;

    // -- Exec
    let error = fixture
        .runtime
        .load_session("no-such-session")
        .await
        .err()
        .ok_or("an unknown session id must fail")?;

    // -- Check
    assert!(
        error.contains("not found"),
        "the error must report the missing session; got: {error}"
    );
    Ok(())
}

#[tokio::test]
async fn list_sessions_filters_to_the_runtime_cwd() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = make_runtime(text_model("unused"))?;
    let prefix = dir_prefix(&fixture.runtime.cwd);
    seed_session(
        &fixture,
        &format!("{prefix}-mine"),
        &[crate::types::Message::user("mine")],
    )
    .await?;
    seed_session(
        &fixture,
        "other-cwd-session",
        &[crate::types::Message::user("other")],
    )
    .await?;

    // -- Exec
    let sessions = fixture
        .runtime
        .list_sessions(&fixture.runtime.cwd)
        .await
        .map_err(|e| format!("list_sessions should succeed: {e}"))?;

    // -- Check
    assert_eq!(
        sessions.len(),
        1,
        "only sessions carrying the cwd prefix may be listed"
    );
    assert_eq!(sessions[0].id, format!("{prefix}-mine"));
    Ok(())
}

#[tokio::test]
async fn list_sessions_omits_sessions_without_messages() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = make_runtime(text_model("unused"))?;
    let prefix = dir_prefix(&fixture.runtime.cwd);
    seed_session(&fixture, &format!("{prefix}-empty"), &[]).await?;
    seed_session(
        &fixture,
        &format!("{prefix}-filled"),
        &[crate::types::Message::user("filled")],
    )
    .await?;

    // -- Exec
    let sessions = fixture
        .runtime
        .list_sessions(&fixture.runtime.cwd)
        .await
        .map_err(|e| format!("list_sessions should succeed: {e}"))?;

    // -- Check
    assert_eq!(
        sessions.len(),
        1,
        "a session without messages must not be listed; got: {sessions:?}"
    );
    assert_eq!(sessions[0].id, format!("{prefix}-filled"));
    Ok(())
}

#[tokio::test]
async fn list_sessions_omits_the_current_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    let prefix = dir_prefix(&fixture.runtime.cwd);
    let current_id = format!("{prefix}-current");
    fixture.runtime.final_session_id = Some(current_id.clone());
    seed_session(
        &fixture,
        &current_id,
        &[crate::types::Message::user("current")],
    )
    .await?;
    seed_session(
        &fixture,
        &format!("{prefix}-other"),
        &[crate::types::Message::user("other")],
    )
    .await?;

    // -- Exec
    let sessions = fixture
        .runtime
        .list_sessions(&fixture.runtime.cwd)
        .await
        .map_err(|e| format!("list_sessions should succeed: {e}"))?;

    // -- Check
    assert_eq!(
        sessions.len(),
        1,
        "the current session must not be listed; got: {sessions:?}"
    );
    assert_eq!(sessions[0].id, format!("{prefix}-other"));
    Ok(())
}
