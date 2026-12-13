//! The TTY execution mode for the `agent` CLI: one turn's transcript painted
//! on its writer.
//!
//! The view is the TUI's transcript drawn as text — the same message blocks, the
//! same one-card-per-call, the same reasoning rail, the same planner spacing — so
//! a run without a full screen still reads as the session the TUI shows. The
//! fold and the paint live in `agnt_tty::transcript_view`; this module owns the
//! turn, the drain it folds from, and the frame's one write.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use agnt_runtime::bus::{AgentTx, CancelEvent, CancelTx};
use agnt_runtime::conversation::contracts::{PluginSession, RuntimeAccess};
use agnt_runtime::orchestrator::run_single_turn;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::policy::UiPolicy;
use agnt_tty::transcript_view::{DEFAULT_WIDTH, TranscriptView};
use nu_protocol::{Span, Value};

use crate::error::{Error, Result};

use super::drain::{TranscriptLanes, settle_drain, spawn_transcript_drain};
use super::{
    A2aContext, AgentLifecycle, TaskTerminal, apply_turn_terminal, attach_a2a_context_session,
    run_with_agent_lifecycle,
};

// region:    --- Types

/// The TTY surface's presentation, bundled to keep the mode entry under the
/// clippy argument-count limit.
pub(crate) struct TtyModeOptions {
    pub ui_policy: UiPolicy,
    /// Whether stderr is a terminal: the whole colour and live-row decision.
    pub is_terminal: bool,
    pub theme_name: agnt_render::ThemeName,
}

// endregion: --- Types

// region:    --- Functions

/// Run a single turn in TTY mode.
///
/// A pending A2A completion event or incoming task takes priority over the
/// CLI-provided `prompt`. When neither is present, `prompt` must be `Some`.
///
/// Publishes the process-wide `AgentEvent::Started`/`Shutdown` pair around the
/// turn, and subscribes the session's plugins to it before the start is
/// published. The drain is best-effort: the observer tasks are detached and the
/// process exits as soon as this returns, so a queued observation gets a bounded
/// moment to land.
pub(crate) async fn run_tty_mode<R, W>(
    runtime: &mut R,
    prompt: Option<String>,
    context: Option<String>,
    options: TtyModeOptions,
    a2a: A2aContext,
    writer: W,
) -> Result<Value>
where
    R: CoreRuntime + RuntimeAccess + SessionPersistence + PluginSession,
    W: Write + Send + 'static,
{
    // The plugin render reads the terminal this session paints into. It is sized
    // here, where the surface owns rows and columns at spawn, and the theme is the
    // one this session resolved: TTY mode paints no theme picker, so the palette
    // is published once and stays.
    let display = runtime.display_context();
    display.set_palette(agnt_tui::rendering::theme::palette_value(
        &options.theme_name.resolve(),
    ));
    display.set_width(u16::try_from(columns(options.is_terminal)).unwrap_or(u16::MAX));

    // Agent events are process-scoped: the channel exists once, and the session's
    // plugins subscribe to it before the start is published.
    let agent_tx = AgentTx::new("agent", 16);
    let session = runtime.observe_session_events();
    let observers = runtime
        .observe_agent_events(&agent_tx)
        .into_iter()
        .collect();
    let agent_lifecycle = AgentLifecycle::start(agent_tx, "tty", session, observers).await;

    let result = run_with_agent_lifecycle(agent_lifecycle, "completed", || {
        run_tty_mode_inner(runtime, prompt, context, options, a2a, writer)
    })
    .await;

    // The session is over: give the session-class observer the bounded moment its
    // queued observations need before the process exits.
    runtime.shutdown_plugins().await;

    result
}

/// The TTY mode's body, without the hook runner setup and drain.
async fn run_tty_mode_inner<R, W>(
    runtime: &mut R,
    prompt: Option<String>,
    context: Option<String>,
    options: TtyModeOptions,
    mut a2a: A2aContext,
    writer: W,
) -> Result<Value>
where
    R: CoreRuntime + RuntimeAccess + SessionPersistence,
    W: Write + Send + 'static,
{
    let cancel_flag = Arc::new(AtomicBool::new(false));

    // Build the transcript surface. Core emits domain records on the bus; this
    // function subscribes the view to them and paints the frame at the turn's
    // end. The theme resolves once, here.
    let theme = agnt_render::Theme::from(&options.theme_name.resolve());
    let view = TranscriptView::new(
        writer,
        columns(options.is_terminal),
        options.is_terminal,
        options.ui_policy,
        theme,
    );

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
                return run_tty_turn(
                    runtime,
                    view,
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
        let result = run_tty_turn(
            runtime,
            view,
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

        // Write back through the one turn→terminal mapping. A transcript has no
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
            "No prompt for --mode tty: pass a PROMPT argument or pipe one on stdin".to_string(),
        ));
    };
    run_tty_turn(runtime, view, &cancel_flag, None, None, prompt, context).await
}

/// Run a single turn in TTY mode, folding its records into the transcript view
/// and mapping SIGINT/cancel to a `CancelEvent` on the bus.
///
/// `task_id` is the external task this turn runs for, or `None` for a prompt
/// the user submitted. It reaches the turn's spine bracket unchanged: the
/// attribution is the caller's, and this helper never decides one.
///
/// Core no longer threads a progress sink through the turn; it publishes domain
/// records on the shared `Bus`. This helper starts the transcript drain, which
/// subscribes the record stream's two lanes and the gate beats, folds each
/// record into the view while the turn runs, and bridges the user's Ctrl+C (via
/// `cancel_flag`) into a `CancelEvent` on `bus.cancel()`.
///
/// `task_cancel_rx` is the server's task-cancel channel. A cancel naming
/// `task_id` is forwarded onto `bus.cancel()` as the same cooperative signal
/// Ctrl+C publishes: the executor's cancel arm owns the turn-end bracket, so
/// this helper never publishes one.
async fn run_tty_turn<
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
    // The view is shared between the drain task and the final flush.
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

    // Drain task: the transcript's own lane set. It runs concurrently with the
    // turn so the records stream into the fold as they are published; the text
    // lane carries the streamed prose the TUI reads from the same records.
    let lanes = TranscriptLanes::new(bus.stream().clone(), bus.dispositions().clone());
    spawn_transcript_drain(runtime, lanes, Arc::clone(&shared), Arc::clone(&stop));

    // Drive the turn. Core publishes records on the bus; the drain task folds
    // them into the view as they arrive.
    let result = run_single_turn(runtime, task_id, prompt, context, Span::unknown())
        .await
        .map_err(Error::from);

    // Bounded settle, then stop: whatever the turn published ahead of the stop
    // lands, and the view paints the turn's transcript.
    settle_drain(&shared, &stop).await;

    result
}

// endregion: --- Functions

// region:    --- Support

/// The columns this surface paints at: the terminal's own, or the fallback a run
/// without one keeps.
fn columns(is_terminal: bool) -> usize {
    if !is_terminal {
        return DEFAULT_WIDTH;
    }
    crossterm::terminal::size().map_or(DEFAULT_WIDTH, |(columns, _)| usize::from(columns))
}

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

// endregion: --- Support
