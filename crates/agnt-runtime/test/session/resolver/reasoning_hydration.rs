//! Rehydrating a session re-emits its thinking rails: the store keeps the
//! reasoning block as a row, the read re-materializes the block, and the
//! resolver hands the surface the record that carries it.

use super::*;

use crate::session::RigStoreConfig;
use crate::session::StoreType;
use crate::session::resolver::{DefaultSessionResolver, SessionResolutionInput, SessionResolver};
use crate::session::settle::FactStore;
use crate::types::Reasoning;

/// One assistant entry holding a thinking block, as `redacted` says.
fn assistant_with_thinking(text: &str, redacted: bool) -> Message {
    Message::Assistant(AssistantMessage::new(vec![
        AssistantContent::Reasoning(Reasoning {
            text: text.to_string(),
            redacted,
            ..Default::default()
        }),
        AssistantContent::Text(Text::new("the answer")),
    ]))
}

/// Seed `session_id`'s log with one prompt and one thought-through answer, and
/// settle it: the store's transcript rows are the settle's write.
async fn seed(rig: &RigStoreConfig, session_id: &str, text: &str, redacted: bool) -> Result<()> {
    let store = rig.open(session_id).await?;
    let mut conversation = rig_memory::load(&*store, session_id)?;
    conversation.extend(vec![
        Message::user("q1"),
        assistant_with_thinking(text, redacted),
    ]);
    rig_memory::save(&*store, session_id, &mut conversation)?;
    let saved = rig_memory::load(&*store, session_id)?;
    FactStore::open(rig)
        .await?
        .settle(crate::session::settle::SettleInput {
            session_id,
            model: "anthropic/claude-sonnet-4-5",
            agent: "tester",
            submitted_millis: 1_790_974_800_000,
            keys: Some(crate::session::settle::entry_keys(saved.entries())),
            records: &[],
            a2a_task: None,
        })
        .await?;
    Ok(())
}

/// The thinking block the resolved session carried, if any.
fn carried_reasoning(
    resolved: &crate::session::resolver::SessionResolution,
) -> Option<(String, bool)> {
    reasoning_blocks(&resolved.initial_records)
        .first()
        .map(|(text, redacted)| (text.unwrap_or_default().to_string(), *redacted))
}

/// WHEN a resumed session stored a thinking block, THE hydration SHALL carry it
/// on the assistant snapshot, so the replay draws the rail the live turn drew.
#[tokio::test]
async fn rehydration_restores_the_stored_thinking_block() -> Result<()> {
    // -- Setup & Fixtures: a session whose answer was thought through.
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let cwd = std::path::PathBuf::from("/home/user/project");
    let prefix = crate::session::prefix::dir_prefix(&cwd);
    let session_id = format!("{prefix}-thinking-hydration");
    seed(&rig, &session_id, "first thought\nsecond thought", false).await?;

    // -- Exec
    let resolved = DefaultSessionResolver::new(rig.clone())
        .resolve(SessionResolutionInput {
            resolves_session: true,
            session_id: Some("thinking-hydration".to_string()),
            cwd,
        })
        .await?;

    // -- Check: the store kept the row, which is the half a resumed session
    // reads back.
    let rows = agnt_storage::RigAdapter::new(rig.facts_blocking()?, &session_id).transcript()?;
    assert!(
        rows.iter().any(|record| matches!(
            record.row(),
            agnt_storage::TranscriptRow::Reasoning { text, redacted }
                if text == "first thought\nsecond thought" && !*redacted
        )),
        "the store keeps the thinking block as its own row: {rows:?}"
    );

    // -- Check: the snapshot carries the block, so the replay draws its rail.
    let carried =
        carried_reasoning(&resolved).ok_or("the resumed session must carry its thinking")?;
    assert_eq!(carried.0, "first thought\nsecond thought");
    assert!(!carried.1);
    Ok(())
}

/// WHEN a withheld block was stored, THE hydration SHALL carry the flag and no
/// text, so the replayed rail shows the placeholder.
#[tokio::test]
async fn rehydration_restores_a_withheld_block() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = tempfile::tempdir()?;
    let rig = RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path().join("cache"));
    let cwd = std::path::PathBuf::from("/home/user/project");
    let prefix = crate::session::prefix::dir_prefix(&cwd);
    let session_id = format!("{prefix}-withheld-hydration");
    seed(&rig, &session_id, "", true).await?;

    // -- Exec
    let resolved = DefaultSessionResolver::new(rig)
        .resolve(SessionResolutionInput {
            resolves_session: true,
            session_id: Some("withheld-hydration".to_string()),
            cwd,
        })
        .await?;

    // -- Check
    let carried =
        carried_reasoning(&resolved).ok_or("the resumed session must carry its withheld block")?;
    assert!(carried.1, "the flag survives the round trip");
    assert!(carried.0.is_empty(), "a withheld block carries no text");
    Ok(())
}
