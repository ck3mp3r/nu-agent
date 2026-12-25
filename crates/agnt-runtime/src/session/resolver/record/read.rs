//! The read: the store's rehydration read of the log a live turn wrote, and the
//! decode a store with no rows still answers.

// region:    --- Modules

use std::sync::Arc;

use agnt_kernel::SessionRecord;
use agnt_storage::TranscriptRehydrate;

use crate::error::RuntimeError;
use crate::session::RigStoreConfig;
use crate::session::transcript::{conversation_entries, record_log};

use super::store::{read_facts, read_rows};

// endregion: --- Modules

// region:    --- Functions

/// The record log of `session_id`: the store's rehydration read.
///
/// The store owns the transcript, so the rows it persisted are its source: the
/// session's log is their projection onto the record vocabulary, and a surface
/// that draws a reload folds exactly what a live turn publishes.
///
/// The rows are written where the session's conversation is: the settle writes
/// them for a settled turn, and the compaction path writes them for a sweep or an
/// undo. This read writes nothing. A store that holds no row — one whose writes
/// were all refused, or one nothing has written yet — is answered by the same
/// decode the writer folds: a store without rows never costs a transcript.
///
/// # Errors
///
/// When the session's log cannot be read.
pub(crate) async fn read_records(
    rig: &RigStoreConfig,
    store: &Arc<dyn rig_memory::Store>,
    session_id: &str,
) -> Result<Vec<SessionRecord>, RuntimeError> {
    let facts = read_facts(rig, session_id).await?;
    let rows = read_rows(rig, session_id).await;
    if !rows.is_empty() {
        return Ok(rows.record_log(&facts.completion_records()));
    }
    let entries = conversation_entries(store, session_id, &facts).await?;
    Ok(record_log(&entries, &facts))
}

// endregion: --- Functions
