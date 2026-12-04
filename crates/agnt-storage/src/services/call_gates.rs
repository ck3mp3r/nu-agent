//! The gate narration each settled call carries: one row per gated call.
//!
//! The record is the producer's own serialized data — the permission facts, with
//! the rendered preview stripped — so the store keeps it as text and never
//! interprets it: the runtime owns the shape.

// region:    --- Modules

use std::sync::Arc;

use sqlx::SqlitePool;

use crate::engine::Work;
use crate::error::{Result, StorageError};
use crate::storage::Storage;

// endregion: --- Modules

// region:    --- Types

/// One gated call's narration, as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallGateFact {
    /// The session the call belongs to.
    pub session_id: String,
    /// The call's id, as the turn knows it.
    pub call: String,
    /// The turn the call ran under.
    pub turn_seq: i64,
    /// The permission facts, serialized by the runtime with the rendered
    /// preview stripped.
    pub record: String,
    /// When the call gated, in milliseconds since the Unix epoch.
    pub gated_millis: i64,
}

/// The call gates of one database.
pub struct CallGates {
    storage: Arc<Storage>,
}

// endregion: --- Types

// region:    --- Constructors

impl CallGates {
    /// The call-gate service over `storage`.
    pub fn new(storage: Arc<Storage>) -> Self {
        Self { storage }
    }
}

// endregion: --- Constructors

// region:    --- Operations

impl CallGates {
    /// Records `fact`, replacing the row the same call already gated with.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the engine is gone, the turn edge does not hold, or
    /// SQLite refuses the write.
    pub async fn record(&self, fact: CallGateFact) -> Result<()> {
        self.storage
            .call(Record(fact))
            .await?
            .map_err(StorageError::from)
    }

    /// The gates `session_id` recorded.
    ///
    /// # Errors
    ///
    /// [`StorageError`] when the engine is gone or SQLite refuses the read.
    pub async fn read(&self, session_id: &str) -> Result<Vec<CallGateFact>> {
        self.storage.call(Read(session_id.to_owned())).await?
    }
}

// endregion: --- Operations

// region:    --- Support

/// One `call_gates` row, as the read selects it.
type GateRow = (String, String, i64, String, i64);

/// Writes one gated call, replacing the row of the same call.
struct Record(CallGateFact);

impl Work for Record {
    type Output = sqlx::Result<()>;

    async fn run(self, pool: SqlitePool) -> Self::Output {
        let fact = self.0;
        let mut tx = pool.begin().await?;
        sqlx::query(
            "INSERT INTO call_gates (session_id, call, turn_seq, record, gated_millis)\n             VALUES (?1, ?2, ?3, ?4, ?5)\n             ON CONFLICT(session_id, call) DO UPDATE SET\n                 turn_seq = excluded.turn_seq,\n                 record = excluded.record,\n                 gated_millis = excluded.gated_millis",
        )
        .bind(&fact.session_id)
        .bind(&fact.call)
        .bind(fact.turn_seq)
        .bind(&fact.record)
        .bind(fact.gated_millis)
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }
}

/// Answers one session's gated calls, in call order.
struct Read(String);

impl Work for Read {
    type Output = Result<Vec<CallGateFact>>;

    async fn run(self, pool: SqlitePool) -> Self::Output {
        let rows: Vec<GateRow> = sqlx::query_as::<_, GateRow>(
            "SELECT session_id, call, turn_seq, record, gated_millis\n             FROM call_gates WHERE session_id = ?1 ORDER BY call",
        )
        .bind(self.0)
        .fetch_all(&pool)
        .await
        .map_err(StorageError::from)?;
        Ok(rows
            .into_iter()
            .map(
                |(session_id, call, turn_seq, record, gated_millis)| CallGateFact {
                    session_id,
                    call,
                    turn_seq,
                    record,
                    gated_millis,
                },
            )
            .collect())
    }
}

// endregion: --- Support
