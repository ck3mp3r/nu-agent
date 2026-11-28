//! The A2A completion records: one stored record per settled turn.
//!
//! The record is the producer's own serialized data, so the store keeps it as
//! text and never interprets it: the runtime owns the shape.

// region:    --- Modules

use std::sync::Arc;

use sqlx::SqlitePool;

use crate::engine::Work;
use crate::error::{Result, StorageError};
use crate::storage::Storage;

// endregion: --- Modules

// region:    --- Types

/// One settled turn's A2A completion record, as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A2aTaskFact {
    /// The session the turn belongs to.
    pub session_id: String,
    /// The turn the record settled with.
    pub turn_seq: i64,
    /// The record, serialized by its producer.
    pub record: String,
}

/// The A2A completion records of one database.
pub struct A2aTasks {
    storage: Arc<Storage>,
}

// endregion: --- Types

// region:    --- Constructors

impl A2aTasks {
    /// The completion-record service over `storage`.
    pub fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }
}

// endregion: --- Constructors

// region:    --- Operations

impl A2aTasks {
    /// The records `session_id` settled, in turn order.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the engine is gone or SQLite refuses the read.
    pub async fn read(&self, session_id: &str) -> Result<Vec<A2aTaskFact>> {
        self.storage.call(Read(session_id.to_owned())).await?
    }
}

// endregion: --- Operations

// region:    --- Support

/// One `a2a_tasks` row, as the read selects it.
type TaskRow = (String, i64, String);

/// Answers one session's completion records, in turn order.
struct Read(String);

impl Work for Read {
    type Output = Result<Vec<A2aTaskFact>>;

    async fn run(self, pool: SqlitePool) -> Self::Output {
        let rows: Vec<TaskRow> = sqlx::query_as::<_, TaskRow>(
            "SELECT session_id, turn_seq, record FROM a2a_tasks WHERE session_id = ?1 ORDER BY turn_seq",
        )
        .bind(self.0)
        .fetch_all(&pool)
        .await
        .map_err(StorageError::from)?;
        Ok(rows
            .into_iter()
            .map(|(session_id, turn_seq, record)| A2aTaskFact {
                session_id,
                turn_seq,
                record,
            })
            .collect())
    }
}

// endregion: --- Support
