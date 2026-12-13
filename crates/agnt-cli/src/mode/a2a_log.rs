//! The non-interactive A2A live log: a standing, promptless mode that renders
//! every A2A task it is handed through the same renderer the interactive mode
//! paints with.
//!
//! Drive mode (decided in task `42fa6503`): record-driven. The log feeds the
//! shared renderer the same records and narration the interactive mode feeds it;
//! it does not fold records into entries and does not lay out frames. These
//! surfaces are append-only line printers, so the entry model's framing buys
//! nothing here and its redraw is exactly what a printer cannot do.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use agnt_a2a::InMemoryTaskStore;
use agnt_runtime::bus::Lifecycle;
use agnt_runtime::orchestrator::external::{ExternalCompletion, ExternalTask};
use agnt_runtime::orchestrator::run_single_turn;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::session::management::SessionPersistence;
use nu_protocol::{Span, Value};

use agnt_tty::UiPolicy;

use crate::error::{Error, Result};

use super::drain::{DrainLanes, settle_drain, spawn_drain};
use super::turn_terminal::{TaskTerminal, apply_turn_terminal};
use super::{A2aContext, BootComplete, LogRenderer, attach_a2a_context_session};

// region:    --- Types

/// One datum the standing log serves: a peer task to run, or a peer's completion
/// that carries a prompt of its own.
enum LogDatum {
    Task(Box<ExternalTask>),
    Completion(Box<ExternalCompletion>),
}

// endregion: --- Types

// region:    --- Functions

/// Announce the boot-complete datum on the standing log's own surface.
///
/// One row, before the drain takes the surface, so it precedes every turn row.
/// The wording and the `-q` gate are the drawer's; this hands it the datum.
pub(crate) fn announce_boot<W: Write>(surface: &mut LogRenderer<W>, boot: &BootComplete) {
    surface.draw_ready(&boot.agent, &boot.local_url);
}

/// Run the A2A live log until both A2A lanes close.
///
/// The log owns no prompt: every turn it runs is one a peer asked for. It serves
/// the lanes one datum at a time, in arrival order, and renders through the same
/// drain module the TTY transcript does — so a peer sees the rows the TTY
/// transcript view draws.
pub(crate) async fn run_log_mode<R>(
    runtime: &mut R,
    ui_policy: UiPolicy,
    surface: agnt_tty::LogSurface,
    theme: agnt_render::Theme,
    boot: BootComplete,
    mut a2a: A2aContext,
) -> Result<usize>
where
    R: CoreRuntime + agnt_runtime::conversation::contracts::RuntimeAccess + SessionPersistence,
{
    let mut surface =
        super::build_renderer(std::io::stderr(), ui_policy, surface, theme, runtime.cwd());
    announce_boot(&mut surface, &boot);
    let renderer = Arc::new(std::sync::Mutex::new(surface));
    let stop = Arc::new(AtomicBool::new(false));
    let bus = runtime.bus_handle();
    let lanes = DrainLanes::new(
        bus.stream().clone(),
        bus.dispositions().clone(),
        bus.narration().clone(),
        bus.lifecycle().clone(),
    );
    spawn_drain(runtime, lanes, Arc::clone(&renderer), Arc::clone(&stop));

    let store = a2a.task_store.clone();
    let lifecycle = bus.lifecycle();
    let mut task_rx = a2a.external_task_rx.take();
    let mut completion_rx = a2a.external_completion_rx.take();
    let mut served = 0usize;
    while let Some(datum) = next_datum(&mut task_rx, &mut completion_rx).await {
        serve_datum(runtime, &store, lifecycle, datum).await;
        served += 1;
    }

    settle_drain(&renderer, &stop).await;
    Ok(served)
}

/// Await the next A2A datum, or `None` once both lanes are closed.
///
/// The two lanes are served one datum at a time and a datum that arrives while a
/// turn runs waits in its lane: the log queues, it never refuses a task the
/// bridge accepted. When neither lane is bound the log has nothing to stand on
/// and answers `None` at once instead of spinning.
async fn next_datum(
    task_rx: &mut Option<tokio::sync::mpsc::Receiver<ExternalTask>>,
    completion_rx: &mut Option<tokio::sync::mpsc::Receiver<ExternalCompletion>>,
) -> Option<LogDatum> {
    loop {
        if task_rx.is_none() && completion_rx.is_none() {
            return None;
        }
        if completion_rx.is_none() {
            match recv_task(task_rx).await {
                Some(task) => return Some(LogDatum::Task(Box::new(task))),
                None => *task_rx = None,
            }
            continue;
        }
        if task_rx.is_none() {
            match recv_completion(completion_rx).await {
                Some(completion) => return Some(LogDatum::Completion(Box::new(completion))),
                None => *completion_rx = None,
            }
            continue;
        }
        tokio::select! {
            received = recv_task(task_rx) => match received {
                Some(task) => return Some(LogDatum::Task(Box::new(task))),
                None => *task_rx = None,
            },
            received = recv_completion(completion_rx) => match received {
                Some(completion) => return Some(LogDatum::Completion(Box::new(completion))),
                None => *completion_rx = None,
            },
        }
    }
}

/// The next task, or never when the lane is unbound.
async fn recv_task(
    rx: &mut Option<tokio::sync::mpsc::Receiver<ExternalTask>>,
) -> Option<ExternalTask> {
    match rx {
        Some(rx) => rx.recv().await,
        None => std::future::pending().await,
    }
}

/// The next completion, or never when the lane is unbound.
async fn recv_completion(
    rx: &mut Option<tokio::sync::mpsc::Receiver<ExternalCompletion>>,
) -> Option<ExternalCompletion> {
    match rx {
        Some(rx) => rx.recv().await,
        None => std::future::pending().await,
    }
}

/// Serve one datum end to end: the turn it asks for, drawn as it runs.
async fn serve_datum<R>(
    runtime: &mut R,
    store: &Option<Arc<InMemoryTaskStore>>,
    lifecycle: &Lifecycle,
    datum: LogDatum,
) where
    R: CoreRuntime + agnt_runtime::conversation::contracts::RuntimeAccess + SessionPersistence,
{
    match datum {
        LogDatum::Task(task) => {
            attach_a2a_context_session(runtime, &task.context_id).await;
            let result = run_single_turn(
                runtime,
                Some(task.task_id.clone()),
                task.prompt.clone(),
                None,
                Span::unknown(),
            )
            .await
            .map_err(Error::from);
            apply_task_terminal(&task.task_id, store, lifecycle, &result);
            if let Err(error) = result {
                log::warn!("A2A task {} ended with an error: {error}", task.task_id);
            }
        }
        LogDatum::Completion(completion) => {
            // A completion carries the task the peer finished. A record that does
            // not bind to the task it names is refused here — the same refusal the
            // bridge makes — and the turn the record derives is the one this log
            // runs, exactly as the single-turn mode runs it.
            match completion.record() {
                Ok(record) => {
                    let result = run_single_turn(
                        runtime,
                        None,
                        record.display_line(),
                        completion.payload_json(),
                        Span::unknown(),
                    )
                    .await
                    .map_err(Error::from);
                    if let Err(error) = result {
                        log::warn!(
                            "A2A completion for task {} ended with an error: {error}",
                            completion.task_id
                        );
                    }
                }
                Err(refusal) => log::warn!(
                    "refusing A2A completion for task {}: {refusal}",
                    completion.task_id
                ),
            }
        }
    }
}

/// Apply the terminal state one served task's turn reached: the task store
/// transition and its row, exactly once per task the log serves.
///
/// The log serves a task and then reaches its terminal here, whatever the turn's
/// outcome — the one place that write-back happens, so a failure path and a
/// success path cannot diverge and no task is left non-terminal.
pub(crate) fn apply_task_terminal(
    task_id: &str,
    store: &Option<Arc<InMemoryTaskStore>>,
    lifecycle: &Lifecycle,
    result: &Result<Value>,
) {
    if let Some(store) = store {
        apply_turn_terminal(store, lifecycle, task_id, TaskTerminal::from_result(result));
    }
}

// endregion: --- Functions
