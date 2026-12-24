//! The turn itself: the drain that folds its records into the view, the cancel
//! sources that reach it, and the settle that ends it.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::orchestrator::run_single_turn;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_tty::TurnReport;
use agnt_tty::transcript_view::TranscriptView;
use nu_protocol::{Span, Value};

use crate::error::{Error, Result};
use crate::mode::drain::{FrameSink, TranscriptLanes, UsageSink, settle_drain};

use super::input::TurnInput;
use super::support::{next_task_cancel, request_cancel};

// region:    --- Types

/// One session's transcript drawer, shared by the loop and the turns it hosts.
///
/// The loop keeps one for the session: a prompt it dispatches publishes no record
/// of its own, so the dispatch enters this item list — and the turn the dispatch
/// starts folds its records into the same list, which is what makes the frame one
/// walk.
pub(crate) type Drawer = Arc<std::sync::Mutex<TranscriptView<std::io::Sink>>>;

/// A turn that has run with its transcript drain beside it, up to the settle.
///
/// The settle is the caller's, because what a finished frame becomes differs by
/// host: the single-turn path writes it to the terminal, and the interactive loop
/// takes its rows and paints them itself.
pub(crate) struct DrainedTurn<R> {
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
    pub(crate) async fn settle_into_report(self) -> (Result<Value>, TurnReport) {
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
pub(crate) async fn run_tty_turn<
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
pub(crate) async fn drain_turn<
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
