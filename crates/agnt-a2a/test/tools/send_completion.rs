//! The binding the send watcher applies before it publishes a completion.
//!
//! The watcher owns the id it subscribed to, so a record the stream reports for
//! any other task is refused here: nothing downstream can tell a spliced record
//! from a real one once it has left this boundary.

use chrono::Utc;

use crate::{A2aCompletionEvent, Task, TaskState, TaskStatus};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the observed task names an id the watcher did not subscribe to, THEN no
/// completion event SHALL be published for it.
#[test]
fn test_tools_send_completion_event_naming_another_task_is_dropped() -> Result<()> {
    // -- Setup & Fixtures
    let task = terminal_task("task-b");

    // -- Exec
    let event = A2aCompletionEvent::from_task(task, "peer", "task-a");

    // -- Check
    assert!(
        event.is_none(),
        "a record naming another task must not be published"
    );
    Ok(())
}

/// WHILE the observed task binds to the subscribed id, THE watcher SHALL
/// publish the completion event unchanged.
#[test]
fn test_tools_send_completion_event_for_the_subscribed_task_is_published() -> Result<()> {
    // -- Setup & Fixtures
    let task = terminal_task("task-a");

    // -- Exec
    let event = A2aCompletionEvent::from_task(task, "peer", "task-a")
        .ok_or("a bound record must be published as its completion")?;

    // -- Check
    assert_eq!(event.task.id, "task-a", "the observed task travels whole");
    assert_eq!(event.agent_name, "peer", "the peer label travels unchanged");
    Ok(())
}

// region:    --- Test Support

/// A completed task named `id`, its every optional field absent.
fn terminal_task(id: &str) -> Task {
    Task {
        id: id.to_string(),
        context_id: None,
        parent_task_id: None,
        status: TaskStatus {
            state: TaskState::Completed,
            timestamp: Utc::now(),
            message: None,
        },
        history: None,
        artifacts: vec![],
        created_at: None,
        metadata: None,
    }
}

// endregion: --- Test Support
