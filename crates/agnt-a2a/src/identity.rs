//! Identifier binding at the transport's ingress boundaries.
//!
//! A record carries identifiers that belong together: the task id names the
//! task, the context id the session, the message id the record itself. This
//! crate accepts such a record at two boundaries — the SSE subscription
//! assembly and the spawn watcher's completion — and both ask the same question:
//! does this identifier belong to the task the record claims? The answer lives
//! here once, so no boundary grows its own copy of the rule.

use crate::{A2aError, IdentityKind};

// region:    --- Functions

/// Accept `declared` as the task id of a record about `expected`, or refuse it
/// naming both ids.
pub(crate) fn accept_task_binding(expected: &str, declared: &str) -> Result<(), A2aError> {
    if declared == expected {
        return Ok(());
    }
    Err(mismatch(IdentityKind::Task, expected, declared))
}

// endregion: --- Functions

// region:    --- Types

/// The identifiers one record set binds, and the refusals a second value
/// implies.
///
/// The set is bound to the task it reports on from the start: every record in
/// it names that task, the first context id a record declares becomes the set's
/// context, and no record may use an identifier the set already binds to
/// something else.
pub(crate) struct BoundIdentity {
    task_id: String,
    context_id: Option<String>,
}

impl BoundIdentity {
    /// An empty binding for the task `task_id`.
    pub(crate) fn new(task_id: &str) -> Self {
        Self {
            task_id: task_id.to_string(),
            context_id: None,
        }
    }

    /// The task id every record in the set reports.
    pub(crate) fn task_id(&self) -> &str {
        &self.task_id
    }

    /// The context id the set has bound, once a record declared one.
    pub(crate) fn context_id(&self) -> Option<&str> {
        self.context_id.as_deref()
    }

    /// Take `declared` as a record's task id; another id is refused, naming
    /// both.
    pub(crate) fn accept_task(&self, declared: &str) -> Result<(), A2aError> {
        accept_task_binding(&self.task_id, declared)
    }

    /// Take `declared` as the set's context id; a second, different id is
    /// refused, naming both.
    pub(crate) fn accept_context(&mut self, declared: Option<&str>) -> Result<(), A2aError> {
        let Some(declared) = declared else {
            return Ok(());
        };
        match self.context_id.as_deref() {
            Some(bound) if bound == declared => Ok(()),
            Some(_) => Err(mismatch(IdentityKind::Context, &self.task_id, declared)),
            None => {
                self.context_id = Some(declared.to_string());
                Ok(())
            }
        }
    }

    /// Take `declared` as a record's message id; an id that already names the
    /// task or the context names no message, so it is refused.
    pub(crate) fn accept_message(&self, declared: &str) -> Result<(), A2aError> {
        let names_another_record =
            declared == self.task_id || self.context_id.as_deref() == Some(declared);
        if names_another_record {
            return Err(mismatch(IdentityKind::Message, &self.task_id, declared));
        }
        Ok(())
    }
}

// endregion: --- Types

// region:    --- Support

/// The refusal for `actual` failing to bind to `task_id` as a `kind` id.
fn mismatch(kind: IdentityKind, task_id: &str, actual: &str) -> A2aError {
    A2aError::IdentityMismatch {
        kind,
        task_id: task_id.to_string(),
        actual: actual.to_string(),
    }
}

// endregion: --- Support
