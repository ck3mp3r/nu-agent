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
use agnt_runtime::orchestrator::external::CompletionPrompt;
use agnt_runtime::orchestrator::run_single_turn;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::session::management::SessionPersistence;
use agnt_tty::TurnReport;
use agnt_tty::policy::UiPolicy;
use agnt_tty::transcript_view::{DEFAULT_WIDTH, TranscriptView};
use nu_protocol::{Span, Value};

use crate::error::{Error, Result};

use super::drain::{FrameSink, TranscriptLanes, UsageSink, settle_drain};
use super::{
    A2aContext, AgentLifecycle, TaskTerminal, attach_a2a_context_session, run_with_agent_lifecycle,
};

// region:    --- Types

/// One session's transcript drawer, shared by the loop and the turns it hosts.
///
/// The loop keeps one for the session: a prompt it dispatches publishes no record
/// of its own, so the dispatch enters this item list — and the turn the dispatch
/// starts folds its records into the same list, which is what makes the frame one
/// walk.
pub(super) type Drawer = Arc<std::sync::Mutex<TranscriptView<std::io::Sink>>>;

/// The TTY surface's presentation, bundled to keep the mode entry under the
/// clippy argument-count limit.
///
/// The mode takes a copy for the session's life: a theme the user confirms moves
/// this value, and every later frame folds at the theme it names.
#[derive(Clone, Copy)]
pub(crate) struct TtyModeOptions {
    pub ui_policy: UiPolicy,
    /// Whether stderr is a terminal: the whole colour and live-row decision.
    pub is_terminal: bool,
    pub theme_name: agnt_render::ThemeName,
}

/// What one turn runs with, beside the runtime and the surface it draws on.
///
/// A turn the user submitted and a turn the mode runs for a peer differ in these
/// facts alone: the prompt, the context slot the model reads beside it, and the
/// external task the spine bracket names.
#[derive(Default)]
pub(super) struct TurnInput {
    /// The server's task-cancel channel, held for the turn that runs for a peer.
    pub task_cancel_rx: Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
    /// The external task this turn runs for, or `None` for a submitted prompt.
    pub task_id: Option<String>,
    /// What the user submitted, or what the peer's prompt text derived.
    pub prompt: String,
    /// The completion's own payload, handed to the turn's context slot.
    pub context: Option<String>,
}

/// A turn that has run with its transcript drain beside it, up to the settle.
///
/// The settle is the caller's, because what a finished frame becomes differs by
/// host: the single-turn path writes it to the terminal, and the interactive loop
/// takes its rows and paints them itself.
pub(super) struct DrainedTurn<R> {
    result: Result<Value>,
    /// The transcript the turn folded, shared with the drain that folded it.
    view: Arc<std::sync::Mutex<R>>,
    /// The usage each of the turn's calls reported, shared with the drain that
    /// folded it.
    usage: UsageSink,
    /// The drain's stop flag: set once the turn's last rows have landed.
    stop: Arc<AtomicBool>,
    /// The drain itself: waited for once the frame is flushed.
    drain: tokio::task::JoinHandle<()>,
}

// endregion: --- Types

// region:    --- DrainedTurn: Impls

impl<W: Write> DrainedTurn<TranscriptView<W>> {
    /// Settle the turn — bounded, then stop, so whatever it published ahead of
    /// the stop lands — and answer its report beside the frame it folded.
    ///
    /// The loop owns a surface that paints nowhere, so the frame is read back as
    /// rows; the single-turn path writes the same frame to its writer instead. A
    /// surface that already handed rows over during the turn answers only what it
    /// has not answered yet, so no row is painted twice.
    pub(super) async fn settle_into_report(self) -> (Result<Value>, TurnReport) {
        settle_drain(&self.view, &self.stop, self.drain).await;
        let rows = match self.view.lock() {
            Ok(mut guard) => guard.pending_rows(),
            Err(_) => Vec::new(),
        };
        let usage = match self.usage.lock() {
            Ok(mut guard) => std::mem::take(&mut *guard),
            Err(_) => Vec::new(),
        };
        (self.result, TurnReport::new(Ok(rows), usage))
    }
}

// endregion: --- DrainedTurn: Impls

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
    let agent_lifecycle = open_tty_lifecycle(runtime, &options).await;

    let result = run_with_agent_lifecycle(agent_lifecycle, "completed", || {
        run_tty_mode_inner(runtime, prompt, context, options, a2a, writer)
    })
    .await;

    // The session is over: give the session-class observer the bounded moment its
    // queued observations need before the process exits.
    runtime.shutdown_plugins().await;

    result
}

/// Open the process-scoped brackets a TTY session runs inside.
///
/// The plugin render reads the terminal this session paints into, so it is sized
/// here, where the surface owns rows and columns at spawn. The theme is the one
/// this session resolved: TTY mode paints no theme picker, so the palette is
/// published once and stays.
///
/// Agent events are process-scoped: the channel exists once, and the session's
/// plugins subscribe to it before the start is published.
pub(super) async fn open_tty_lifecycle<R>(
    runtime: &mut R,
    options: &TtyModeOptions,
) -> AgentLifecycle
where
    R: RuntimeAccess + PluginSession,
{
    let display = runtime.display_context();
    display.set_palette(agnt_tui::rendering::theme::palette_value(
        &options.theme_name.resolve(),
    ));
    display.set_width(u16::try_from(columns(options.is_terminal)).unwrap_or(u16::MAX));

    let agent_tx = AgentTx::new("agent", 16);
    let session = runtime.observe_session_events();
    let observers = runtime
        .observe_agent_events(&agent_tx)
        .into_iter()
        .collect();
    AgentLifecycle::start(agent_tx, "tty", session, observers).await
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
    )
    .with_cwd(runtime.cwd());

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
        // One render path: the turn's prompt is the completion's own derivation and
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
                    TurnInput {
                        context: completion.payload_json(),
                        prompt: record.prompt_text(),
                        ..TurnInput::default()
                    },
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
            TurnInput {
                task_cancel_rx,
                task_id: Some(task.task_id.clone()),
                prompt: task.prompt,
                ..TurnInput::default()
            },
        )
        .await;

        // Write back through the one turn→terminal mapping. A transcript has no
        // spine listener, so the in-hand transition also publishes the row an
        // observer attributes; with no listener there is nothing to consume it
        // twice.
        if let Some(store) = &a2a.task_store {
            TaskTerminal::from_result(&result).write_terminal(
                store,
                runtime.bus_handle().lifecycle(),
                &task.task_id,
            );
        }

        return result;
    }

    let Some(prompt) = prompt else {
        return Err(Error::Custom(
            "No prompt for --mode tty: pass a PROMPT argument or pipe one on stdin".to_string(),
        ));
    };
    run_tty_turn(
        runtime,
        view,
        &cancel_flag,
        TurnInput {
            prompt,
            context,
            ..TurnInput::default()
        },
    )
    .await
}

/// Run a single turn in TTY mode, folding its records into the transcript view
/// and mapping SIGINT/cancel to a `CancelEvent` on the bus.
///
/// `task_id` is the external task this turn runs for, or `None` for a prompt
/// the user submitted. It reaches the turn's spine bracket unchanged: the
/// attribution is the caller's, and this helper never decides one.
///
/// Core publishes progress as domain records on the shared `Bus`, never as a
/// sink handed into the turn. This helper starts the transcript drain, which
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
    input: TurnInput,
) -> Result<Value> {
    let turn = drain_turn(
        runtime,
        Arc::new(std::sync::Mutex::new(renderer)),
        cancel_flag,
        input,
        None,
    )
    .await;

    // Bounded settle, then stop: whatever the turn published ahead of the stop
    // lands, and the view paints the turn's transcript.
    settle_drain(&turn.view, &turn.stop, turn.drain).await;

    turn.result
}

/// Run one turn with the transcript drain beside it, up to the settle.
///
/// The settle is the caller's: the single-turn path writes the frame to its
/// writer, and the loop takes the rows and paints them itself. The drawer is the
/// caller's too, because the loop keeps one for the session: the dispatch a turn
/// is handed is the drawer's item already, and the turn folds its records into
/// the same list.
pub(super) async fn drain_turn<
    RU: CoreRuntime + RuntimeAccess,
    R: agnt_tty::renderer::UiRenderer + Send + 'static,
>(
    runtime: &mut RU,
    view: Arc<std::sync::Mutex<R>>,
    cancel_flag: &Arc<AtomicBool>,
    input: TurnInput,
    frames: FrameSink,
) -> DrainedTurn<R> {
    use std::sync::atomic::Ordering as AtomicOrdering;

    let bus = runtime.bus_handle();
    let TurnInput {
        task_cancel_rx,
        task_id,
        prompt,
        context,
    } = input;
    // The usage the turn reports is shared between the drain task and the final
    // settle.
    let shared = view;
    let usage: UsageSink = Arc::new(std::sync::Mutex::new(Vec::new()));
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
    let lanes = TranscriptLanes::new(
        bus.stream().clone(),
        bus.dispositions().clone(),
        bus.narration().clone(),
    );
    let drain = lanes.spawn(
        runtime,
        Arc::clone(&shared),
        Arc::clone(&usage),
        Arc::clone(&stop),
        frames,
    );

    // Drive the turn. Core publishes records on the bus; the drain task folds
    // them into the view as they arrive.
    let result = run_single_turn(runtime, task_id, prompt, context, Span::unknown())
        .await
        .map_err(Error::from);

    DrainedTurn {
        result,
        view: shared,
        usage,
        stop,
        drain,
    }
}

// endregion: --- Functions

// region:    --- Support

/// The columns this surface paints at: the terminal's own, or the fallback a run
/// without one keeps.
pub(super) fn columns(is_terminal: bool) -> usize {
    if !is_terminal {
        return DEFAULT_WIDTH;
    }
    crossterm::terminal::size().map_or(DEFAULT_WIDTH, |(columns, _)| usize::from(columns))
}

/// The columns a transcript row is planned at: the pane this surface paints in, less
/// the side margin the pane keeps and the columns it reserves on the right.
///
/// The loop's chrome is composed at the same pane, so a row planned here stands under
/// the margin the rest of the pane keeps.
pub(super) fn content_columns(is_terminal: bool) -> usize {
    let columns = u16::try_from(columns(is_terminal)).unwrap_or(u16::MAX);
    usize::from(agnt_tty::transcript_view::content_columns(columns))
}

/// Publish the one cooperative cancel signal on the bus.
///
/// Every cancel source this surface observes — SIGINT and an A2A task cancel —
/// converges here: the executor's cancel arm turns the signal into the turn-end
/// bracket, so this surface only speaks the signal.
pub(super) async fn request_cancel(cancel: &CancelTx) {
    let _ = cancel.send(CancelEvent::Requested).await;
}

/// Await the next task-cancel id, or never complete when no channel is bound.
///
/// Returns `None` when the channel is present but closed, and releases the
/// receiver so a caller selecting over this future does not spin on a closed
/// channel.
pub(super) async fn next_task_cancel(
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
