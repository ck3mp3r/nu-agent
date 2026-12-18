//! The row's shapes: one block of a transcript, the payload its kind carries,
//! and the footer facts a user row records.

// region:    --- Modules

use crate::services::ToolCallStatus;

// endregion: --- Modules

// region:    --- Types

/// One transcript row: the data the store keeps for one block of a session's
/// transcript, and the identity it derives from that data.
///
/// The id is a function of the fields, so it can never disagree with them: there
/// is no constructor that takes one, and no field holds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptRecord {
    pub(super) session: String,
    pub(super) row_seq: i64,
    pub(super) turn_seq: Option<i64>,
    pub(super) row: TranscriptRow,
}

/// The kind of a transcript row, with the payload that kind carries.
///
/// The variant is the classification; a consumer that acts on the difference
/// matches it, and the layer that prints a block owns the text it prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptRow {
    /// The user's own text, with the footer facts its settled turn recorded.
    User {
        content: String,
        stamp: Option<TranscriptStamp>,
    },
    /// The model's answer.
    Assistant { content: String },
    /// A system message the session recorded.
    System { content: String },
    /// One tool call, and the outcome it settled with.
    ///
    /// `call_id` is the join key the entries carry: the id the model gave the
    /// call, which the answer to it names in turn. `name` is the name the model
    /// asked for; `executed_name` is the name the result carries, which differs
    /// after a hook repaired the call.
    ///
    /// `arguments`, `result`, `success`, `status` and `error_kind` are each
    /// absent when the store never recorded them: a call the turn stopped
    /// carries its arguments and no result, a call no attribution reached
    /// carries no status, and a success carries no failure classification.
    ///
    /// `error_kind` is the failure's classification as the outcome stated it,
    /// kept as the stable wire name that classification is written in
    /// (`timeout`, `not_found`, …): the store keeps the name the settle carried,
    /// and the projection parses it back once. A row written before the column
    /// existed carries none, and replays the fallback its disposition names.
    Tool {
        call_id: String,
        name: String,
        executed_name: Option<String>,
        arguments: Option<String>,
        result: Option<String>,
        success: Option<bool>,
        status: Option<ToolCallStatus>,
        error_kind: Option<String>,
    },
    /// The summary a compaction left in place of the region it swept.
    ///
    /// The variant is the author's classification: a block authored by the
    /// compaction is this row, and every other block is the user's own.
    Compaction { content: String },
    /// The reasoning a model showed: its text, or a redacted block with none.
    Reasoning { text: String, redacted: bool },
}

/// The footer facts one user row carries: the instant its turn was submitted,
/// and the identities the turn ran under.
///
/// A stamp exists only for a turn that recorded an instant which can stand
/// behind a footer, so `millis` is not optional. The identities are: a turn
/// without a persona records none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptStamp {
    /// When the turn was submitted, in milliseconds since the Unix epoch.
    pub millis: i64,
    /// The model identity the turn ran under, `vendor/model`.
    pub model: Option<String>,
    /// The persona identity that answered the turn.
    pub agent: Option<String>,
}

// endregion: --- Types

// region:    --- Constructors

impl TranscriptRecord {
    /// The row at position `row_seq` of `session`, with no turn bound yet.
    pub fn new(session: impl Into<String>, row_seq: i64, row: TranscriptRow) -> Self {
        Self {
            session: session.into(),
            row_seq,
            turn_seq: None,
            row,
        }
    }

    /// This row bound to the turn that persisted it.
    ///
    /// The binding is the row's causal anchor, so it sits beside the session
    /// and the position rather than inside any one kind's payload: every kind
    /// of row can be the one a turn wrote.
    pub fn with_turn_seq(mut self, turn_seq: Option<i64>) -> Self {
        self.turn_seq = turn_seq;
        self
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl TranscriptRecord {
    /// The session the row belongs to.
    pub fn session(&self) -> &str {
        &self.session
    }

    /// The row's position within its session's transcript.
    pub fn row_seq(&self) -> i64 {
        self.row_seq
    }

    /// The turn that persisted the row, `None` when no settled turn holds it.
    pub fn turn_seq(&self) -> Option<i64> {
        self.turn_seq
    }

    /// The kind of row this is, with its payload.
    pub fn row(&self) -> &TranscriptRow {
        &self.row
    }
}

impl TranscriptRow {
    /// The `kind` column value this row kind stores.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::User { .. } => "user",
            Self::Assistant { .. } => "assistant",
            Self::System { .. } => "system",
            Self::Tool { .. } => "tool",
            Self::Compaction { .. } => "compaction",
            Self::Reasoning { .. } => "reasoning",
        }
    }
}

impl TranscriptStamp {
    /// The stamp the optional stamp columns carry, refused when an identity
    /// outlives its instant.
    ///
    /// A stamp exists only for a turn that recorded an instant, so identities
    /// with no instant are refused rather than folded into a stamp the write
    /// never produces.
    pub(crate) fn from_columns(
        millis: Option<i64>,
        model: Option<String>,
        agent: Option<String>,
    ) -> crate::error::Result<Option<Self>> {
        match millis {
            Some(millis) => Ok(Some(Self {
                millis,
                model,
                agent,
            })),
            None if model.is_none() && agent.is_none() => Ok(None),
            None => Err(crate::error::StorageError::Custom(
                "the transcript stores a stamp identity with no instant".to_owned(),
            )),
        }
    }
}

// endregion: --- Accessors
