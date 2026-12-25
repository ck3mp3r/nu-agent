//! The store's two faces the record needs: the fact tables a session settled,
//! and the transcript read the rows answer.

// region:    --- Modules

use std::sync::Arc;

use crate::error::RuntimeError;
use crate::session::RigStoreConfig;
use crate::session::settle::{FactStore, SessionFacts};
use agnt_storage::{RigAdapter, Storage, TranscriptRecord};

// endregion: --- Modules

// region:    --- Functions

/// The facts of `session_id`, or none when the database cannot be read.
///
/// A reload that cannot read the facts still hydrates its transcript: every
/// row then reads its stored verdict and no entry carries a turn.
pub(super) async fn read_facts(
    rig: &RigStoreConfig,
    session_id: &str,
) -> Result<SessionFacts, RuntimeError> {
    let facts = match FactStore::open(rig).await {
        Ok(facts) => facts,
        Err(error) => {
            log::warn!("failed to open the session's fact tables: {error}");
            return Ok(SessionFacts::default());
        }
    };
    match facts.read(session_id).await {
        Ok(facts) => Ok(facts),
        Err(error) => {
            log::warn!("failed to read the session's facts: {error}");
            Ok(SessionFacts::default())
        }
    }
}

/// The engine of `rig`'s database.
pub(super) async fn open_store(rig: &RigStoreConfig) -> Result<Arc<Storage>, RuntimeError> {
    let config = rig.clone();
    crate::session::blocking::on_pool(move || config.facts_blocking())
        .await
        .map_err(|e| RuntimeError::Custom(format!("failed to open the fact tables: {e}")))?
        .map_err(|e| RuntimeError::Custom(format!("failed to open the fact tables: {e}")))
}

/// The session's transcript rows, and none when the store cannot answer.
///
/// A store that will not open, and a read it refuses, are logged and answer no
/// row: the reload then draws the decode the store's writer folds.
pub(super) async fn read_rows(rig: &RigStoreConfig, session_id: &str) -> Vec<TranscriptRecord> {
    let storage = match open_store(rig).await {
        Ok(storage) => storage,
        Err(error) => {
            log::warn!("failed to open the session's fact tables: {error}");
            return Vec::new();
        }
    };
    match read_transcript(storage, session_id).await {
        Ok(rows) => rows,
        Err(error) => {
            log::warn!("failed to read the transcript of '{session_id}': {error}");
            Vec::new()
        }
    }
}

/// The session's transcript rows, as the store reads them.
pub(super) async fn read_transcript(
    storage: Arc<Storage>,
    session_id: &str,
) -> Result<Vec<TranscriptRecord>, RuntimeError> {
    let session = session_id.to_owned();
    crate::session::blocking::on_pool(move || {
        RigAdapter::new(storage, session)
            .transcript()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| RuntimeError::Custom(format!("failed to read the transcript: {e}")))?
    .map_err(|e| RuntimeError::Custom(format!("failed to read the transcript: {e}")))
}

// endregion: --- Functions
