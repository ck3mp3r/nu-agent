//! The standing log's serve contract: every task it serves reaches its terminal
//! exactly once, whatever the turn's outcome, and two tasks served back to back
//! (the queueing decision — the log queues, it never refuses) each keep their own
//! terminal.

use super::*;

use crate::mode::BootComplete;
use crate::mode::a2a_log::apply_task_terminal;

use agnt_tty::policy::{ContentTier, UiPolicy, Verbosity};
use agnt_tty::{LogFormat, LogSurface};

/// A task in `Working`, the state a task sits in while its turn runs.
fn working_task(store: &InMemoryTaskStore) -> Result<Task> {
    let task = store.create_task(None, None, None);
    store
        .update_status(&task.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;
    Ok(task)
}

/// The lifecycle rows a store transition published, one per served task.
fn terminal_rows(events: &[LifecycleEvent]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                LifecycleEvent::TaskCompleted { .. } | LifecycleEvent::TaskFailed { .. }
            )
        })
        .count()
}

/// WHEN a served turn succeeds, THEN its task completes in the store and one
/// `TaskCompleted` row is published.
#[tokio::test]
async fn apply_task_terminal_completes_the_task_once() -> Result<()> {
    // -- Setup & Fixtures
    let store = InMemoryTaskStore::default();
    let task = working_task(&store)?;
    let bus = agnt_runtime::bus::Bus::default();
    let mut lifecycle_rx = bus.lifecycle().subscribe();
    let lifecycle = bus.lifecycle();
    let result: crate::error::Result<Value> = Ok(Value::string("done", Span::unknown()));
    let store_handle = Some(std::sync::Arc::new(store));

    // -- Exec
    apply_task_terminal(&task.id, &store_handle, lifecycle, &result);

    // -- Check
    let mut rows = Vec::new();
    while let Ok(row) = lifecycle_rx.try_recv() {
        rows.push(row);
    }
    assert_eq!(terminal_rows(&rows), 1, "one terminal row: {rows:?}");
    let stored = store_handle
        .as_ref()
        .ok_or("the store handle")?
        .get_task(&task.id)
        .map_err(|e| format!("{e:?}"))?;
    assert_eq!(stored.status.state, TaskState::Completed);
    Ok(())
}

/// WHEN a served turn fails, THEN its task fails in the store and one
/// `TaskFailed` row is published: the failure path takes the same road.
#[tokio::test]
async fn apply_task_terminal_fails_the_task_once() -> Result<()> {
    // -- Setup & Fixtures
    let store = InMemoryTaskStore::default();
    let task = working_task(&store)?;
    let bus = agnt_runtime::bus::Bus::default();
    let mut lifecycle_rx = bus.lifecycle().subscribe();
    let lifecycle = bus.lifecycle();
    let result: crate::error::Result<Value> = Err(crate::error::Error::Custom("boom".to_string()));
    let store_handle = Some(std::sync::Arc::new(store));

    // -- Exec
    apply_task_terminal(&task.id, &store_handle, lifecycle, &result);

    // -- Check
    let mut rows = Vec::new();
    while let Ok(row) = lifecycle_rx.try_recv() {
        rows.push(row);
    }
    assert_eq!(terminal_rows(&rows), 1, "one terminal row: {rows:?}");
    let stored = store_handle
        .as_ref()
        .ok_or("the store handle")?
        .get_task(&task.id)
        .map_err(|e| format!("{e:?}"))?;
    assert_eq!(stored.status.state, TaskState::Failed);
    Ok(())
}

/// WHEN a second task was queued behind a running turn, THEN it is served after
/// it and keeps its own terminal: the log queues in arrival order and refuses
/// nothing the bridge accepted.
#[tokio::test]
async fn queued_tasks_are_served_in_order_each_with_one_terminal() -> Result<()> {
    // -- Setup & Fixtures: both tasks are accepted before either is served.
    let store = std::sync::Arc::new(InMemoryTaskStore::default());
    let first = working_task(&store)?;
    let second = working_task(&store)?;
    let bus = agnt_runtime::bus::Bus::default();
    let mut lifecycle_rx = bus.lifecycle().subscribe();
    let lifecycle = bus.lifecycle();
    let store_handle = Some(std::sync::Arc::clone(&store));
    let ok: crate::error::Result<Value> = Ok(Value::string("done", Span::unknown()));

    // -- Exec: served one at a time, in arrival order.
    apply_task_terminal(&first.id, &store_handle, lifecycle, &ok);
    apply_task_terminal(&second.id, &store_handle, lifecycle, &ok);

    // -- Check
    let mut rows = Vec::new();
    while let Ok(row) = lifecycle_rx.try_recv() {
        rows.push(row);
    }
    assert_eq!(terminal_rows(&rows), 2, "one row per task: {rows:?}");
    for task in [&first, &second] {
        let stored = store.get_task(&task.id).map_err(|e| format!("{e:?}"))?;
        assert_eq!(
            stored.status.state,
            TaskState::Completed,
            "task {} keeps its own terminal",
            task.id
        );
    }
    let order: Vec<&str> = rows
        .iter()
        .filter_map(|event| match event {
            LifecycleEvent::TaskCompleted { task_id, .. } => Some(task_id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(order, vec![first.id.as_str(), second.id.as_str()]);
    Ok(())
}

/// WHEN no task store is bound, THEN the terminal write-back is a no-op: the
/// log serves the turn and invents no transition it cannot make.
#[tokio::test]
async fn apply_task_terminal_without_a_store_writes_nothing() -> Result<()> {
    // -- Setup & Fixtures
    let bus = agnt_runtime::bus::Bus::default();
    let mut lifecycle_rx = bus.lifecycle().subscribe();
    let lifecycle = bus.lifecycle();
    let result: crate::error::Result<Value> = Ok(Value::string("done", Span::unknown()));

    // -- Exec
    apply_task_terminal("task-without-store", &None, lifecycle, &result);

    // -- Check
    let mut rows = Vec::new();
    while let Ok(row) = lifecycle_rx.try_recv() {
        rows.push(row);
    }
    assert_eq!(terminal_rows(&rows), 0, "nothing published: {rows:?}");
    Ok(())
}

/// WHEN the standing log opens, THEN the surface carries the boot datum as its
/// first row: the agent identity, the bound URL and the ready marker, once.
#[test]
fn boot_complete_announce_draws_the_boot_datum_once() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::<u8>::new();
    let mut surface = log_surface(&mut bytes, log_policy(false));
    let boot = BootComplete {
        agent: "planner".to_string(),
        local_url: "http://127.0.0.1:7788".to_string(),
    };

    // -- Exec
    boot.announce(&mut surface);

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert_eq!(out.lines().count(), 1, "one row, got: {out:?}");
    assert!(out.contains("planner"), "names the agent: {out:?}");
    assert!(
        out.contains("http://127.0.0.1:7788"),
        "names the bound URL and its port: {out:?}"
    );
    assert!(out.contains("ready"), "marks readiness: {out:?}");
    Ok(())
}

/// WHEN the operator passed `-q`, THEN the log surface carries no boot row: the
/// banner answers to the same override every other row does.
#[test]
fn boot_complete_announce_is_silent_under_quiet() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::<u8>::new();
    let mut surface = log_surface(&mut bytes, log_policy(true));
    let boot = BootComplete {
        agent: "planner".to_string(),
        local_url: "http://127.0.0.1:7788".to_string(),
    };

    // -- Exec
    boot.announce(&mut surface);

    // -- Check
    assert!(
        String::from_utf8(bytes)?.trim().is_empty(),
        "quiet suppresses the boot row"
    );
    Ok(())
}

// region:    --- Test Support

/// The surface the standing log paints on, over a captured sink.
fn log_surface(bytes: &mut Vec<u8>, policy: UiPolicy) -> LogRenderer<&mut Vec<u8>> {
    crate::mode::build_renderer(
        bytes,
        policy,
        LogSurface::standing(false, LogFormat::Text),
        agnt_render::Theme::from(&agnt_render::ThemeName::CatppuccinMocha.resolve()),
        std::path::Path::new("."),
    )
}

/// The standing log's policy at one quiet setting.
fn log_policy(quiet: bool) -> UiPolicy {
    UiPolicy {
        quiet,
        verbosity: if quiet {
            Verbosity::Quiet
        } else {
            Verbosity::Normal
        },
        tier: ContentTier::Calls,
    }
}

// endregion: --- Test Support
