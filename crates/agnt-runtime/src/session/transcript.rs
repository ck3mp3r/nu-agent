//! The session's conversation as its record log, and the rows the store keeps it
//! as.
//!
//! The write is the settle's and the compaction path's. A settled turn's
//! conversation is already saved when the settle lands, and a sweep or an undo
//! rewrites the conversation without a turn; each folds the log its conversation
//! decodes to into the rows a reload reads back. The read the reload makes writes
//! nothing: a store holding no row answers with the same decode, drawn as the
//! transcript.

// region:    --- Modules

use std::collections::HashMap;
use std::sync::Arc;

use agnt_kernel::SessionRecord;
use agnt_storage::{Entries, RigAdapter, Storage, TranscriptFold};

use super::blocking::on_pool;
use super::resolver::{StoredEntry, hydrate_transcript_records};
use super::settle::SessionFacts;
use crate::error::RuntimeError;

// endregion: --- Modules

// region:    --- Conversation

/// The entries of `session_id`'s conversation, each joined to the turn that
/// persisted it by rig's key.
///
/// The link is a key lookup against the attribution table, never a pairing by
/// position: an entry no settled turn holds reads `None`.
///
/// # Errors
///
/// When the session's log cannot be read.
pub(crate) async fn conversation_entries(
    store: &Arc<dyn rig_memory::Store>,
    session_id: &str,
    facts: &SessionFacts,
) -> Result<Vec<StoredEntry>, RuntimeError> {
    let store = Arc::clone(store);
    let session = session_id.to_owned();
    let read = on_pool(move || rig_memory::load(&*store, &session)).await;
    let conversation = match read {
        Ok(loaded) => loaded.map_err(|e| {
            RuntimeError::Custom(format!("Failed to load session '{session_id}': {e}"))
        })?,
        Err(e) => {
            return Err(RuntimeError::Custom(format!(
                "Failed to load session '{session_id}': {e}"
            )));
        }
    };
    let turns = facts.entry_turns();
    Ok(conversation
        .entries()
        .map(|entry| {
            let key = super::settle::entry_keys([entry]);
            StoredEntry {
                message: entry.message.clone(),
                author: entry.author.cloned(),
                turn_seq: key.first().and_then(|key| turns.get(key)).copied(),
            }
        })
        .collect())
}

/// The record log `entries` decode to under `facts`: the one vocabulary a live
/// turn publishes, and the fold's one input.
///
/// The gate narration does not ride it. The log is folded into rows, and a gate's
/// card is derived where the tool can render again — no row carries a prompt a
/// session already settled. A `SessionRecord::Permission` folds to no row either
/// way.
pub(crate) fn record_log(entries: &[StoredEntry], facts: &SessionFacts) -> Vec<SessionRecord> {
    hydrate_transcript_records(
        entries,
        &facts.status_map(),
        &facts.error_kind_map(),
        &facts.turns,
        &facts.completion_records(),
        &HashMap::new(),
    )
}

// endregion: --- Conversation

// region:    --- Write

/// Writes `session_id`'s conversation as its transcript rows.
///
/// The conversation is read through `storage`, so the writer needs the store's
/// own handle and nothing else. A conversation the store cannot read, and a
/// write it refuses, are logged and never propagated: the rows the store kept
/// stand as they were, and the empty-store fallback still draws the session's
/// transcript.
pub(crate) async fn record(storage: &Arc<Storage>, session_id: &str, facts: &SessionFacts) {
    let store: Arc<dyn rig_memory::Store> =
        Arc::new(RigAdapter::new(Arc::clone(storage), session_id));
    let entries = match conversation_entries(&store, session_id, facts).await {
        Ok(entries) => entries,
        Err(error) => {
            log::warn!("Skipping the transcript write of '{session_id}': {error}");
            return;
        }
    };
    let rows = record_log(&entries, facts).transcript_rows(session_id);
    if let Err(error) = Entries::new(Arc::clone(storage))
        .record_transcript(rows)
        .await
    {
        log::warn!("failed to record the transcript of '{session_id}': {error}");
    }
}

// endregion: --- Write
