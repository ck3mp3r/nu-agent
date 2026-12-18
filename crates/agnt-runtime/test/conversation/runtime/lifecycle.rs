//! `SessionState`, `SessionPersistence`, and accessor tests driven through the
//! real `AgentConversationRuntime`.
//!
//! The suite is split into topical sub-files. The `seed_session` helper lives
//! here; each sub-file pulls it in with `use super::*;`.

// region:    --- Modules

#[path = "lifecycle/accessors.rs"]
mod accessors;
#[path = "lifecycle/attach.rs"]
mod attach;
#[path = "lifecycle/compaction.rs"]
mod compaction;
#[path = "lifecycle/loading.rs"]
mod loading;
#[path = "lifecycle/session.rs"]
mod session;
#[path = "lifecycle/switch.rs"]
mod switch;

// endregion: --- Modules

use super::harness::*;
use super::*;
use crate::session::rig_state::SessionStateStore;

/// Seed the rig-memory store of `id` with `messages`, then write the state
/// records so the session's `meta.json` listing carries the message count.
async fn seed_session(
    fixture: &RuntimeFixture,
    id: &str,
    messages: &[crate::types::Message],
) -> Result<()> {
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(id)
        .await
        .map_err(|e| format!("rig store should open: {e:?}"))?;
    let mut conversation = rig_memory::load(&*store, id)?;
    conversation.extend(messages.iter().cloned());
    rig_memory::save(&*store, id, &mut conversation)?;
    Arc::clone(&store)
        .write_state_records("test/model".to_string(), None)
        .await?;
    Ok(())
}
