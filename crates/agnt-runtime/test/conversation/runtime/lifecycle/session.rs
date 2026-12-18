use super::super::harness::*;
use super::super::*;
use super::*;

use crate::session::management::{SessionPersistence, SessionState};
use crate::session::prefix::dir_prefix;

#[tokio::test]
async fn clear_session_keeps_the_store() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    let session_id = fixture
        .runtime
        .final_session_id
        .clone()
        .ok_or("fixture must carry a session id")?;
    seed_session(
        &fixture,
        &session_id,
        &[crate::types::Message::user("hello")],
    )
    .await?;

    // -- Exec
    fixture.runtime.clear_session();

    // -- Check
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(&session_id)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let stored = rig_memory::load(&*store, &session_id)?;
    assert_eq!(
        stored.messages().len(),
        1,
        "clearing a session must not touch the append-only store"
    );
    Ok(())
}

#[tokio::test]
async fn new_session_derives_a_prefixed_id_from_the_cwd() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    let previous = fixture.runtime.final_session_id.clone();
    let expected_prefix = dir_prefix(&fixture.runtime.cwd);

    // -- Exec
    fixture.runtime.new_session();

    // -- Check
    let new_id = fixture
        .runtime
        .final_session_id
        .clone()
        .ok_or("new_session must set a session id")?;
    assert!(
        new_id.starts_with(&format!("{expected_prefix}-")),
        "the new session id must carry the cwd prefix; got: {new_id}"
    );
    assert_ne!(Some(new_id), previous, "new_session must mint a fresh id");
    Ok(())
}

#[tokio::test]
async fn session_persistence_reports_cwd_and_current_session_id() -> Result<()> {
    // -- Setup & Fixtures
    let fixture = make_runtime(text_model("unused"))?;

    // -- Exec & Check
    assert_eq!(fixture.runtime.cwd(), fixture.root());
    assert_eq!(fixture.runtime.current_session_id(), Some("test-session"));
    Ok(())
}
