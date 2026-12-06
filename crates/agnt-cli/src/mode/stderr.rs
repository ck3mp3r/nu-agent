//! Stderr (TTY) execution mode for the `agent` CLI.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use agnt_runtime::bus::{AgentTx, CancelEvent, CancelTx, StrictSubscription};
use agnt_runtime::conversation::contracts::{PluginSession, RuntimeAccess};
use agnt_runtime::orchestrator::run_single_turn;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::{PermissionRecord, SessionRecord};
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::policy::UiPolicy;
use agnt_tty::renderer::RenderInput;
use agnt_tty::{StderrUiFactory, UiRendererFactory};
use nu_protocol::{Span, Value};

use crate::error::{Error, Result};

use super::{
    A2aContext, AgentLifecycle, TaskTerminal, apply_turn_terminal, attach_a2a_context_session,
    run_with_agent_lifecycle,
};

/// Run a single turn in stderr mode.
///
/// A pending A2A completion event or incoming task takes priority over the
/// CLI-provided `prompt`. When neither is present, `prompt` must be `Some`.
///
/// Publishes the process-wide `AgentEvent::Started`/`Shutdown` pair around the
/// turn, and subscribes the session's plugins to it before the start is
/// published. The drain is best-effort: the observer tasks are detached and the
/// process exits as soon as this returns, so a queued observation gets a bounded
/// moment to land.
pub async fn run_stderr_mode<R>(
    runtime: &mut R,
    prompt: Option<String>,
    context: Option<String>,
    ui_policy: UiPolicy,
    stderr_is_tty: bool,
    theme_name: agnt_render::ThemeName,
    a2a: A2aContext,
) -> Result<Value>
where
    R: CoreRuntime + RuntimeAccess + SessionPersistence + PluginSession,
{
    // The plugin render reads the terminal this session paints into. It is sized
    // here, where the surface owns rows and columns at spawn, and the theme is the
    // one this session resolved: stderr mode paints no theme picker, so the
    // palette is published once and stays.
    let display = runtime.display_context();
    display.set_palette(agnt_tui::rendering::theme::palette_value(
        &theme_name.resolve(),
    ));
    display.set_width(if stderr_is_tty {
        crossterm::terminal::size().map_or(0, |(columns, _)| columns)
    } else {
        0
    });

    // Agent events are process-scoped: the channel exists once, and the session's
    // plugins subscribe to it before the start is published.
    let agent_tx = AgentTx::new("agent", 16);
    let session = runtime.observe_session_events();
    let observers = runtime
        .observe_agent_events(&agent_tx)
        .into_iter()
        .collect();
    let agent_lifecycle = AgentLifecycle::start(agent_tx, "stderr", session, observers).await;

    let result = run_with_agent_lifecycle(agent_lifecycle, "completed", || {
        run_stderr_mode_inner(
            runtime,
            prompt,
            context,
            ui_policy,
            stderr_is_tty,
            theme_name,
            a2a,
        )
    })
    .await;

    // The session is over: give the session-class observer the bounded moment its
    // queued observations need before the process exits.
    runtime.shutdown_plugins().await;

    result
}

/// The stderr-mode body, without the hook runner setup and drain.
async fn run_stderr_mode_inner<R>(
    runtime: &mut R,
    prompt: Option<String>,
    context: Option<String>,
    ui_policy: UiPolicy,
    stderr_is_tty: bool,
    theme_name: agnt_render::ThemeName,
    mut a2a: A2aContext,
) -> Result<Value>
where
    R: CoreRuntime + RuntimeAccess + SessionPersistence,
{
    let cancel_flag = Arc::new(AtomicBool::new(false));

    // Build the stderr renderer. In stderr mode core emits domain events on the
    // bus; this function subscribes to the bus channels and forwards each event
    // to the renderer while the turn runs. The theme resolves once, here: the
    // TTY surface paints what it is handed and never reads the theme name.
    let theme = agnt_render::Theme::from(&theme_name.resolve());
    let stderr_renderer =
        StderrUiFactory::new(std::io::stderr(), stderr_is_tty, theme).create(ui_policy);

    // Move the raw A2A channels onto the runtime vocabulary. The call is
    // idempotent, so a context already bridged by the dispatch layer is left
    // as-is. One scheduler turn lets the forwarders move a task the server
    // already queued onto the bridged channels before the drain below.
    a2a.bridge_a2a_channels();
    tokio::task::yield_now().await;

    // The task-cancel channel reaches only the turn that runs for a peer task:
    // a completion and a local prompt have no task a cancel could name.
    let task_cancel_rx = a2a.task_cancel_rx.take();

    // Check for external completion events first (highest priority).
    if let Some(rx) = &mut a2a.external_completion_rx
        && let Ok(completion) = rx.try_recv()
    {
        // One render path: the turn's prompt is the record's own derivation and
        // the model reads the record through the per-turn context, exactly as
        // the interactive loop dispatches it.
        //
        // A carried record that does not bind to the task the completion names
        // is refused: no turn runs and no row is drawn from it, so the drain
        // falls through to the next source.
        match completion.record() {
            Ok(record) => {
                return run_stderr_turn(
                    runtime,
                    stderr_renderer,
                    &cancel_flag,
                    None,
                    None,
                    record.display_line(),
                    completion.payload_json(),
                )
                .await;
            }
            Err(refusal) => log::warn!(
                "refusing A2A completion for task {}: {refusal}",
                completion.task_id
            ),
        }
    }

    // Then check for pending external tasks. The bridge already resolved the
    // context id and built the prompt from it.
    if let Some(rx) = &mut a2a.external_task_rx
        && let Ok(task) = rx.try_recv()
    {
        attach_a2a_context_session(runtime, &task.context_id).await;
        let result = run_stderr_turn(
            runtime,
            stderr_renderer,
            &cancel_flag,
            // The turn runs for this peer task, so its spine bracket carries
            // the id the caller holds in hand, and a cancel naming that id
            // stops it.
            task_cancel_rx,
            Some(task.task_id.clone()),
            task.prompt,
            None,
        )
        .await;

        // Write back through the one turn→terminal mapping. stderr has no
        // spine listener, so the in-hand transition also publishes the row an
        // observer attributes; with no listener there is nothing to consume it
        // twice.
        if let Some(store) = &a2a.task_store {
            apply_turn_terminal(
                store,
                runtime.bus_handle().lifecycle(),
                &task.task_id,
                TaskTerminal::from_result(&result),
            );
        }

        return result;
    }

    let Some(prompt) = prompt else {
        return Err(Error::Custom(
            "No prompt provided for stderr mode".to_string(),
        ));
    };
    run_stderr_turn(
        runtime,
        stderr_renderer,
        &cancel_flag,
        None,
        None,
        prompt,
        context,
    )
    .await
}

/// Run a single turn in stderr mode, forwarding bus lifecycle events to the
/// renderer and mapping SIGINT/cancel to a `CancelEvent` on the bus.
///
/// `task_id` is the external task this turn runs for, or `None` for a prompt
/// the user submitted. It reaches the turn's spine bracket unchanged: the
/// attribution is the caller's, and this helper never decides one.
///
/// Core no longer threads a progress sink through the turn; it publishes domain
/// records on the shared `Bus`. This helper subscribes to the stream, narration,
/// and lifecycle concerns, draws each datum on the stderr renderer while the
/// turn runs, and bridges the user's Ctrl+C (via `cancel_flag`) into a
/// `CancelEvent` on `bus.cancel()`.
///
/// `task_cancel_rx` is the server's task-cancel channel. A cancel naming
/// `task_id` is forwarded onto `bus.cancel()` as the same cooperative signal
/// Ctrl+C publishes: the executor's cancel arm owns the turn-end bracket, so
/// this helper never publishes one.
async fn run_stderr_turn<
    RU: CoreRuntime + RuntimeAccess,
    R: agnt_tty::renderer::UiRenderer + Send + 'static,
>(
    runtime: &mut RU,
    renderer: R,
    cancel_flag: &Arc<AtomicBool>,
    task_cancel_rx: Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
    task_id: Option<String>,
    prompt: String,
    context: Option<String>,
) -> Result<Value> {
    use std::sync::atomic::Ordering as AtomicOrdering;

    let bus = runtime.bus_handle();
    // The renderer is shared between the drain task and the final flush.
    let shared = Arc::new(std::sync::Mutex::new(renderer));
    let stop = Arc::new(AtomicBool::new(false));

    // Spawn a task that drains both cancel sources into the bus cancel channel
    // while the turn runs: the SIGINT-set flag, and the server's task-cancel
    // channel. A cancel naming this turn's task forwards the one cooperative
    // signal the executor honors mid-turn; the bracket it publishes stays the
    // executor's.
    let signal_flag = Arc::clone(cancel_flag);
    let cancel_tx = bus.cancel().clone();
    let running_task_id = task_id.clone();
    runtime.spawn(async move {
        let mut task_cancel_rx = task_cancel_rx;
        let mut forwarded = false;
        loop {
            tokio::select! {
                _ = tokio::time::sleep(std::time::Duration::from_millis(10)) => {
                    if signal_flag.swap(false, AtomicOrdering::SeqCst) {
                        request_cancel(&cancel_tx).await;
                    }
                }
                received = next_task_cancel(&mut task_cancel_rx) => {
                    match received {
                        Some(id) if running_task_id.as_deref() == Some(id.as_str()) => {
                            if !forwarded {
                                forwarded = true;
                                request_cancel(&cancel_tx).await;
                            }
                        }
                        // A cancel for any other task names a turn this process
                        // is not running, so there is nothing here to stop.
                        Some(id) => log::info!(
                            "dropping task cancel for {id}: this turn runs for {}",
                            running_task_id.as_deref().unwrap_or("a local prompt")
                        ),
                        // The channel closed; the SIGINT arm keeps its cadence.
                        None => {}
                    }
                }
            }
        }
    });

    // Drain task: subscribe to the concerns the turn publishes on and draw each
    // datum on the shared renderer. The stream carries the ordered records, the
    // narration tail the streamed text, and the lifecycle spine the turn steps.
    // Runs concurrently with the turn so events stream in real time.
    let drain_shared = Arc::clone(&shared);
    let drain_stop = Arc::clone(&stop);
    let drain_bus = bus.clone();
    runtime.spawn(async move {
        let mut stream_rx = drain_bus.stream().subscribe();
        let mut disposition_rx = drain_bus.dispositions().subscribe();
        let mut narration_rx = drain_bus.narration().subscribe();
        let mut lifecycle_rx = drain_bus.lifecycle().subscribe();
        // Emit a periodic Tick so the stderr spinner animates while the turn
        // runs (the renderer's tick gate throttles it).
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(16));
        loop {
            if drain_stop.load(AtomicOrdering::SeqCst) {
                break;
            }
            tokio::select! {
                Ok(record) = stream_rx.recv() => {
                    if let Ok(mut guard) = drain_shared.lock() {
                        guard.draw(RenderInput::Record(&record));
                    }
                }
                Ok(permission) = disposition_rx.recv() => {
                    // The gate beats ride the lossless lane. Each is wrapped into
                    // the record form the renderer already draws, so the renderer
                    // is untouched by the lane split.
                    draw_permission_lane(&mut disposition_rx, permission, |record| {
                        if let Ok(mut guard) = drain_shared.lock() {
                            guard.draw(RenderInput::Record(record));
                        }
                    });
                }
                Ok(event) = narration_rx.recv() => {
                    if let Ok(mut guard) = drain_shared.lock() {
                        guard.draw(RenderInput::Narration(&event));
                    }
                }
                Ok(event) = lifecycle_rx.recv() => {
                    if let Ok(mut guard) = drain_shared.lock() {
                        guard.draw(RenderInput::Lifecycle(&event));
                    }
                }
                _ = tick.tick() => {
                    if let Ok(mut guard) = drain_shared.lock() {
                        guard.tick();
                    }
                }
            }
        }
    });

    // Drive the turn. Core publishes events on the bus; the drain task forwards
    // them to the renderer as they arrive.
    let result = run_single_turn(runtime, task_id, prompt, context, Span::unknown())
        .await
        .map_err(Error::from);

    // Give the drain task a moment to process the final events before we stop it.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;

    // Stop the drain task and flush any remaining events.
    stop.store(true, AtomicOrdering::SeqCst);
    if let Ok(mut guard) = shared.lock() {
        guard.flush();
    }

    result
}

// region:    --- Support

/// Publish the one cooperative cancel signal on the bus.
///
/// Every cancel source this surface observes — SIGINT and an A2A task cancel —
/// converges here: the executor's cancel arm turns the signal into the turn-end
/// bracket, so this surface only speaks the signal.
async fn request_cancel(cancel: &CancelTx) {
    let _ = cancel.send(CancelEvent::Requested).await;
}

/// Await the next task-cancel id, or never complete when no channel is bound.
///
/// Returns `None` when the channel is present but closed, and releases the
/// receiver so a caller selecting over this future does not spin on a closed
/// channel.
async fn next_task_cancel(
    rx: &mut Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
) -> Option<String> {
    match rx {
        Some(inner) => {
            let received = inner.recv().await;
            if received.is_none() {
                *rx = None;
            }
            received
        }
        None => std::future::pending().await,
    }
}

/// Draw every gate beat queued on the dispositions lane, this wake's beat
/// included, oldest first.
///
/// The lane is strict: nothing is lost, so the drain runs to empty instead of
/// stopping at a lag. Each beat is wrapped into the record form the renderer
/// already draws, which is what keeps the renderer untouched by the lane split.
/// Answers how many beats were drawn.
pub(crate) fn draw_permission_lane(
    rx: &mut StrictSubscription<PermissionRecord>,
    first: PermissionRecord,
    mut draw: impl FnMut(&SessionRecord),
) -> usize {
    let mut drawn = 1;
    let record = SessionRecord::Permission(first);
    draw(&record);
    while let Ok(permission) = rx.try_recv() {
        let record = SessionRecord::Permission(permission);
        draw(&record);
        drawn += 1;
    }
    drawn
}

// endregion: --- Support
