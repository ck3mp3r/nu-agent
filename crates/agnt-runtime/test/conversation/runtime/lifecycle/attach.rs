use super::super::harness::*;
use super::super::*;
use super::*;

use agnt_kernel::SessionRecord;

use crate::session::management::SessionPersistence;

#[tokio::test]
async fn attach_session_hydrates_a_known_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;
    seed_session(
        &fixture,
        "attached-session",
        &[crate::types::Message::user("attached prompt")],
    )
    .await?;

    // -- Exec
    let transcript = fixture
        .runtime
        .attach_session("attached-session")
        .await
        .map_err(|e| format!("attach_session should succeed: {e}"))?;

    // -- Check
    assert_eq!(
        fixture.runtime.current_session_id(),
        Some("attached-session")
    );
    let prompt = transcript
        .iter()
        .find_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt),
            _ => None,
        })
        .ok_or("the persisted message must hydrate")?;
    assert_eq!(prompt.text, "attached prompt");
    Ok(())
}

#[tokio::test]
async fn attach_session_returns_an_empty_transcript_for_an_unknown_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("unused"))?;

    // -- Exec
    let transcript = fixture
        .runtime
        .attach_session("fresh-session")
        .await
        .map_err(|e| format!("attach_session should succeed: {e}"))?;

    // -- Check
    assert!(transcript.is_empty(), "a fresh session starts empty");
    assert_eq!(fixture.runtime.current_session_id(), Some("fresh-session"));
    Ok(())
}

/// WHEN the runtime attaches to a session whose turns settled, THE user row
/// SHALL carry the recorded facts: the attach joins by key exactly as the
/// startup resolver does.
#[tokio::test]
async fn attach_session_stamps_the_joined_turns_facts() -> Result<()> {
    // -- Setup & Fixtures: a store on disk, so the facts one open writes are the
    // facts the next open reads.
    let mut fixture = make_runtime(text_model("unused"))?;
    fixture.runtime.session = crate::conversation::state::memory::MemoryState::new(
        crate::session::RigStoreConfig::new(crate::session::StoreType::Sqlite)
            .with_cache_dir(fixture.root().join("attach-facts")),
    );
    let session_id = "test-attach-facts";
    seed_session(
        &fixture,
        session_id,
        &[crate::types::Message::user("the prompt")],
    )
    .await?;
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(session_id)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let saved = rig_memory::load(&*store, session_id)?;
    let keys = crate::session::settle::entry_keys(saved.entries());
    let facts = fixture
        .runtime
        .session
        .inner_memory()
        .facts()
        .await
        .map_err(|e| format!("facts should open: {e:?}"))?;
    facts
        .settle(crate::session::settle::SettleInput {
            session_id,
            model: "openai/gpt-5",
            agent: "coder",
            submitted_millis: 1_790_974_800_000,
            keys: Some(keys),
            records: &[],
            a2a_task: None,
        })
        .await?;

    // -- Exec
    let snapshots = fixture.runtime.attach_session(session_id).await?;

    // -- Check: the attach path's row carries the recorded facts.
    let prompt = snapshots
        .iter()
        .find_map(|record| match record {
            SessionRecord::Prompt(prompt) => Some(prompt),
            _ => None,
        })
        .ok_or("the attach must hydrate the prompt")?;
    assert_eq!(
        prompt.stamps.millis,
        Some(1_790_974_800_000),
        "the attach joins by key exactly as the startup path does"
    );
    assert_eq!(prompt.stamps.model.as_deref(), Some("openai/gpt-5"));
    assert_eq!(prompt.stamps.agent.as_deref(), Some("coder"));
    Ok(())
}
