//! The runtime-owned external task vocabulary.
//!
//! An external task is work that arrives from outside this agent: the caller
//! already minted the conversation context and the prompt, so an
//! [`ExternalTask`] carries both. The agent only needs to dispatch the turn, or
//! report back through an [`ExternalTaskStore`] when it cannot.
//!
//! The projection records below are the runtime's own shape for a protocol task:
//! data only, every field typed, nothing reduced to prose. The transport crate
//! converts into them once at its bridge, so this crate never depends on it.

pub use agnt_kernel::{
    A2aTaskRecord, ExternalArtifact, ExternalDataContent, ExternalFileContent, ExternalMessage,
    ExternalPart, ExternalRole, ExternalTaskRecord, ExternalTaskState, ExternalTaskStatus,
};

// region:    --- Types

/// A task that arrived from an external caller.
///
/// The `context_id` is already resolved at the boundary that accepted the
/// task — the loop never mints one — so the loop attaches the session it names.
pub struct ExternalTask {
    /// Caller-assigned identifier of this task.
    pub task_id: String,
    /// Conversation context the turn belongs to.
    pub context_id: String,
    /// The prompt to run for this task.
    pub prompt: String,
    /// The message the caller sent, every part typed.
    pub message: ExternalMessage,
    /// The URL the caller says it serves from, when it named one.
    pub sender_url: String,
    /// The task this one was spawned by, when the caller named one.
    pub parent_task_id: Option<String>,
}

/// A completion notification for a task this agent sent elsewhere.
///
/// The `task_id` names the REMOTE task, so it keys the notification on its way
/// to the prompt queue but never becomes a local attribution: the turn a
/// completion runs is the agent's own, not a turn for a task a caller handed
/// this agent.
///
/// The notification carries data only: the terminal task and the peer's label.
/// The row's text is derived from them by [`A2aTaskRecord::display_line`], and
/// the model reads the same record through the per-turn payload slot, so no
/// rendering is stored here for either reader.
pub struct ExternalCompletion {
    /// Identifier of the remote task that reached a terminal state.
    pub task_id: String,
    /// The local label of the peer this task was sent to.
    pub agent_label: String,
    /// The terminal task the notification reported, every field carried.
    pub task: ExternalTaskRecord,
}

/// Why a completion's carried record does not bind to the task it claims.
///
/// A refusal is typed, never inferred from a rendered string: the dispatch reads
/// the variant to decide, and the log reads the same variant to say why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingRefusal {
    /// The carried record names a task other than the one the completion names.
    TaskId,
    /// A message id on the carried record names the task, the context, or the
    /// parent task. An identifier belongs to one record, so a message id that
    /// names a task is not a message id at all.
    MessageId,
}

impl core::fmt::Display for BindingRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::TaskId => f.write_str("the carried record names another task"),
            Self::MessageId => f.write_str("a message id names a task instead of a message"),
        }
    }
}

impl std::error::Error for BindingRefusal {}

/// The rejection seam for external tasks.
///
/// A task whose caller transitioned it to a running state must reach a terminal
/// state even though no turn can run for it, so the loop reports the rejection
/// through this store instead of dropping the task.
pub trait ExternalTaskStore {
    /// Record `task_id` as rejected, with `reason` as the recorded cause.
    fn reject_task(&self, task_id: &str, reason: &str) -> core::result::Result<(), String>;

    /// Whether `task_id` already holds a terminal state in the store.
    ///
    /// A cancel reaches the store before its signal reaches the loop, so the
    /// loop reads this at dispatch: a task the caller already ended must not
    /// start a turn. The default answers `false` — a store that cannot report
    /// state lets every queued prompt dispatch as before.
    fn is_task_terminal(&self, _task_id: &str) -> bool {
        false
    }
}

// endregion: --- Types

// region:    --- Implementations

impl ExternalCompletion {
    /// Whether the carried record binds to the task this completion names.
    ///
    /// A completion and its record reach the loop from a transport that may
    /// have spliced them: a record can be published under an id it does not
    /// carry, and a status message can name a task instead of a message.
    /// Nothing downstream can tell such a snapshot from a real one, so the
    /// binding is checked here, at the one boundary that composes both the row
    /// and the turn payload.
    ///
    /// The check reads typed fields only: no rendered text is parsed, and no
    /// distinction is inferred from a message string.
    pub fn binding(&self) -> core::result::Result<(), BindingRefusal> {
        if self.task.id != self.task_id {
            return Err(BindingRefusal::TaskId);
        }
        let Some(message) = &self.task.status.message else {
            return Ok(());
        };
        let message_id = message.message_id.as_str();
        let names_a_task = message_id == self.task.id
            || self.task.context_id.as_deref() == Some(message_id)
            || self.task.parent_task_id.as_deref() == Some(message_id);
        if names_a_task {
            return Err(BindingRefusal::MessageId);
        }
        Ok(())
    }

    /// The completion as the kernel's record: the terminal task the peer
    /// reported and the label of the peer it was sent to.
    ///
    /// This conversion is the notification's one shape change. The record is
    /// what the row carries and what the model reads, so both readers work from
    /// the same value. The interactive dispatch and the stderr flow are its
    /// callers.
    ///
    /// A carried record that does not bind to the task the completion names is
    /// refused here: a spliced snapshot produces no record, so neither the row
    /// nor the turn can carry it.
    pub fn record(&self) -> core::result::Result<A2aTaskRecord, BindingRefusal> {
        self.binding()?;
        Ok(A2aTaskRecord {
            task: self.task.clone(),
            agent_label: self.agent_label.clone(),
        })
    }

    /// The carried record as one JSON block, derived on use.
    ///
    /// The dispatch hands this to the turn's per-turn payload slot, so the model
    /// reads the result from the turn instead of fetching the task again.
    /// Nothing stores it: it is serialized once per dispatch, straight from the
    /// carried record, and it is the same record the row publishes.
    ///
    /// `None` when the carried record does not bind to this completion, or if
    /// the derived serializers of these data-only records fail, which they
    /// cannot: every key is a `String` and every value is already a JSON value.
    /// The dispatch boundary and the stderr turn are its callers.
    pub fn payload_json(&self) -> Option<String> {
        serde_json::to_string(&self.record().ok()?).ok()
    }
}

/// The default store: no external task store is configured.
///
/// Used as the type-parameter default so loop construction sites that wire no
/// external task store keep compiling unchanged.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoExternalTaskStore;

impl ExternalTaskStore for NoExternalTaskStore {
    fn reject_task(&self, _task_id: &str, _reason: &str) -> core::result::Result<(), String> {
        Err("no external task store configured".to_string())
    }
}

// endregion: --- Implementations

// region:    --- Functions

/// Derive the internal session-store key for an external `context_id`.
///
/// The returned key is `{prefix}-{context_id}`, where `prefix` is the path-hash
/// prefix that scopes sessions to a working directory. The key format IS the
/// mapping — no registry is needed.
pub fn external_session_key(prefix: &str, context_id: &str) -> String {
    format!("{prefix}-{context_id}")
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/orchestrator/external.rs"]
mod external_test;

// endregion: --- Tests
