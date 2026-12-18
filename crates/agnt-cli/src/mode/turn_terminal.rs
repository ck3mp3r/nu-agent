//! The one turn→terminal mapping: the store transition a finished turn reaches,
//! and the task-terminal row it publishes.

use agnt_a2a::InMemoryTaskStore;
use agnt_runtime::bus::{Lifecycle, LifecycleEvent};
use agnt_runtime::utils::value_ext::extract_response_text_from_value;
use nu_protocol::Value;

use crate::error::Result;

// region:    --- Types

/// The terminal state one turn reaches for the task it ran.
///
/// The single vocabulary every turn→terminal writer shares. The spine listener
/// maps a task-terminal row to one of these; the TTY in-hand path maps its
/// one-shot result to one. Both then take the same road through
/// [`TaskTerminal::write_terminal`], so the store transition exists once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskTerminal {
    /// The turn finished; `output` is the response text.
    Completed { output: String },
    /// The turn failed or was cancelled; `error` is the reason text.
    Failed { error: String },
}

// endregion: --- Types

// region:    --- TaskTerminal

impl TaskTerminal {
    // --- Constructors ---

    /// The terminal a one-shot turn result reaches.
    ///
    /// A success completes with the response text; any error fails with its
    /// message.
    pub fn from_result(result: &Result<Value>) -> Self {
        match result {
            Ok(response) => Self::Completed {
                output: extract_response_text_from_value(response),
            },
            Err(error) => Self::Failed {
                error: error.to_string(),
            },
        }
    }

    /// The terminal a task-terminal spine row reports, with the task it names.
    ///
    /// `None` for every lifecycle record that is not a task terminal.
    pub fn from_lifecycle_row(event: &LifecycleEvent) -> Option<(&str, Self)> {
        match event {
            LifecycleEvent::TaskCompleted { task_id, output } => Some((
                task_id.as_str(),
                Self::Completed {
                    output: output.clone(),
                },
            )),
            LifecycleEvent::TaskFailed { task_id, error } => Some((
                task_id.as_str(),
                Self::Failed {
                    error: error.clone(),
                },
            )),
            _ => None,
        }
    }

    // --- Accessors ---

    /// The spine row this terminal publishes for `task_id`.
    pub fn lifecycle_row(&self, task_id: &str) -> LifecycleEvent {
        match self {
            Self::Completed { output } => LifecycleEvent::TaskCompleted {
                task_id: task_id.to_string(),
                output: output.clone(),
            },
            Self::Failed { error } => LifecycleEvent::TaskFailed {
                task_id: task_id.to_string(),
                error: error.clone(),
            },
        }
    }

    // --- Methods ---

    /// Transition `task_id` to this terminal state in `store`.
    ///
    /// Store errors are logged, never propagated: an invalid transition means
    /// another driver already reached the terminal, which is benign.
    pub fn apply_to_store(&self, store: &InMemoryTaskStore, task_id: &str) {
        let transition = match self {
            Self::Completed { output } => store.complete_task(task_id, output),
            Self::Failed { error } => store.fail_task(task_id, error),
        };
        if let Err(e) = transition {
            log::warn!("Failed to apply the turn terminal to A2A task {task_id}: {e}");
        }
    }

    /// The one turn→terminal mapping: `task_id` reaches this terminal, and the
    /// matching row is published so every observer attributes the outcome.
    ///
    /// Store and publish failures are logged, never propagated: a write-back
    /// failure must not fail the turn. Its two drivers are the TUI's spine
    /// listener and the TTY in-hand path; the listener instead takes the row's
    /// own [`TaskTerminalRow::apply_terminal`], which is the transition alone.
    pub(crate) fn write_terminal(
        &self,
        store: &InMemoryTaskStore,
        lifecycle: &Lifecycle,
        task_id: &str,
    ) {
        self.apply_to_store(store, task_id);
        if let Err(e) = lifecycle.publish(self.lifecycle_row(task_id)) {
            log::warn!("Failed to publish the task-terminal row for {task_id}: {e}");
        }
    }
}

// endregion: --- TaskTerminal

// region:    --- TaskTerminalRow

/// A task-terminal spine row's own store write.
///
/// The TUI listener consumed the row this transition would publish, so the row
/// itself is the driver: it maps itself to a [`TaskTerminal`] and takes the same
/// transition the TTY in-hand path takes. Other rows are ignored.
pub(crate) trait TaskTerminalRow {
    fn apply_terminal(&self, store: &InMemoryTaskStore);
}

impl TaskTerminalRow for LifecycleEvent {
    fn apply_terminal(&self, store: &InMemoryTaskStore) {
        let Some((task_id, terminal)) = TaskTerminal::from_lifecycle_row(self) else {
            return;
        };
        terminal.apply_to_store(store, task_id);
    }
}

// endregion: --- TaskTerminalRow
