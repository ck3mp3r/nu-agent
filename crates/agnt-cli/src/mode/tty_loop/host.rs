//! The loop host: the lifecycle bracket, the channels the two halves meet on, and
//! the select that serves every turn.
//!
//! The terminal read blocks until the user types something, so the loop runs on a
//! thread of its own and the turns run here, on the runtime the session owns
//! across all of them. The select is the whole host: a finished loop, a confirmed
//! picker row, a pending completion, a peer task, and a prompt the user submitted,
//! each served in that order of precedence and one at a time.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use agnt_runtime::bus::CancelTx;
use agnt_runtime::conversation::contracts::{GateChannelSource, PluginSession, RuntimeAccess};
use agnt_runtime::hook::GateChannels;
use agnt_runtime::orchestrator::external::CompletionPrompt;
use agnt_runtime::protocol::McpManagement;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::events::PermissionRecord;
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::session::management::{SessionPersistence, SessionState};
use agnt_tty::transcript_view::TranscriptView;
use agnt_tty::{LoopPaint, LoopPosting, LoopSurface, SelectionAsk, SwitchReport, TurnRequest};
use nu_protocol::{Span, Value};

use crate::error::{Error, Result};

use super::super::tty::{Drawer, TtyModeOptions, content_columns, open_tty_lifecycle};
use super::super::{
    A2aContext, TaskTerminal, attach_a2a_context_session, run_with_agent_lifecycle,
};
use super::command::{serve_command, toggle_mcp};
use super::location::SessionLocation;
use super::selection::{apply_theme, picker_catalogs};
use super::turn::{PeerTurn, next_peer, peer_turn_report, post, serve_under_loop, turn_report};
use super::{LoopRun, ModeHand, PickerCatalogs, SelectionHand, StartTurn, apply_selection};

// region:    --- Types

/// The turn start the loop is handed: a request in, and the select reads it.
///
/// The start cannot wait on the turn — the loop is synchronous and a turn it
/// awaited could read no gate — so it hands the request over the channel the
/// select reads and answers nothing.
struct TurnStart {
    requests: tokio::sync::mpsc::UnboundedSender<TurnRequest>,
}

/// The process terminal's loop.
pub(crate) struct TerminalLoop;

// endregion: --- Types

// region:    --- Functions

/// Whether a TTY run opens the interactive loop.
///
/// The loop hosts the session the caller handed nothing in for. A prompt on the
/// command line, or one piped in on stdin, is the landed single-turn run, and a
/// run with no terminal to read keys from has no loop to open.
pub(crate) fn opens_loop(prompt: Option<&str>, stdin_is_terminal: bool) -> bool {
    prompt.is_none() && stdin_is_terminal
}

/// Run the interactive session: the loop on the terminal, the turns on this
/// runtime, both inside the process-scoped lifecycle.
///
/// `a2a` carries the peer lanes the session serves beside the prompt line, as the
/// single-turn path takes them: empty for a local run, bridged for the A2A
/// subcommand.
pub(crate) async fn run_tty_loop_mode<R, W, L>(
    runtime: &mut R,
    options: TtyModeOptions,
    a2a: A2aContext,
    writer: W,
    loop_run: L,
) -> Result<Value>
where
    R: CoreRuntime
        + RuntimeAccess
        + SessionPersistence
        + ModelSwitching
        + PluginSession
        + McpManagement
        + SessionState
        + GateChannelSource
        + Send,
    W: Write + Send + 'static,
    L: LoopRun<W> + Send + 'static,
{
    let agent_lifecycle = open_tty_lifecycle(runtime, &options).await;

    let result = run_with_agent_lifecycle(agent_lifecycle, "completed", || {
        run_tty_loop_inner(runtime, &options, a2a, writer, loop_run)
    })
    .await;

    // The session is over: give the session-class observer the bounded moment its
    // queued observations need before the process exits.
    runtime.shutdown_plugins().await;

    result
}

/// The loop host's body, without the lifecycle bracket.
async fn run_tty_loop_inner<R, W, L>(
    runtime: &mut R,
    options: &TtyModeOptions,
    mut a2a: A2aContext,
    writer: W,
    loop_run: L,
) -> Result<Value>
where
    R: CoreRuntime
        + RuntimeAccess
        + SessionPersistence
        + ModelSwitching
        + PluginSession
        + McpManagement
        + SessionState
        + GateChannelSource
        + Send,
    W: Write + Send + 'static,
    L: LoopRun<W> + Send + 'static,
{
    // The presentation the session paints with, held for its whole life: a theme
    // the user confirms moves this copy, so every frame folded after it is drawn
    // in the theme now active and the loop is told the same name it applied. The
    // drawer is the session's for the same reason: the prompt the loop dispatches
    // enters its item list, and every turn the loop hosts folds into the same one.
    let mut options = *options;

    // Move the raw A2A channels onto the runtime vocabulary. The call is
    // idempotent, so a context already bridged by the dispatch layer is left
    // as-is; the loop then reads the lanes the bridge installed.
    a2a.bridge_a2a_channels();

    let (prompt_tx, mut prompts) = tokio::sync::mpsc::unbounded_channel::<TurnRequest>();
    let start_turn = TurnStart {
        requests: prompt_tx,
    };

    // The two gate ends are the mode's: the loop draws the ask it is handed and
    // sends back the decision the user chose, and the runtime's resolver answers
    // its asks through the same pair. Handing the runtime one end and the loop the
    // other is what binds an ask to the person who can answer it; the runtime
    // holds its ends for the whole session, so every turn it runs is gated the same
    // way.
    let (gate_ask_tx, gate_asks) = std::sync::mpsc::channel::<PermissionRecord>();
    let (gate_answers, gate_answer_rx) = std::sync::mpsc::channel::<PermissionRecord>();
    runtime.set_gate_channels(Some(GateChannels::new(gate_ask_tx, gate_answer_rx)));

    // The loop's cancel hand is a plain channel too, because the loop is not async:
    // one thread pumps the requests onto the receiver the select awaits, so a cancel
    // is served while the turn it names runs.
    let (cancel_tx, cancel_requests) = std::sync::mpsc::channel::<()>();
    let mut prompt_cancels = cancel_intake(cancel_requests);

    // A confirmed picker row comes back as the runtime's own switch request, and
    // the catalogs the pickers open over are read here, once: the loop opens them
    // from data and reads nothing itself.
    let (selection_tx, mut selections) = tokio::sync::mpsc::unbounded_channel::<SelectionAsk>();
    let selections_hand = SelectionHand::new(selection_tx);
    // The answer to a confirmed row travels back on its own channel: the loop
    // paints what the switch did, and the mode is the only end that knows.
    let (switch_tx, switch_rx) = std::sync::mpsc::channel::<SwitchReport>();
    let paint = LoopPaint {
        theme: agnt_render::Theme::from(&options.theme_name.resolve()),
        use_color: options.is_terminal,
        ..picker_catalogs(runtime).await
    };

    // The session's drawer: one item list for every row this surface ever paints,
    // and the loop and its turns both fold into it.
    let drawer = session_drawer(runtime, &options, &paint);
    let surface = LoopSurface::new(paint, Arc::clone(&drawer));

    // What the mode hands the loop beside keys: the frame of each turn it runs
    // for a peer and the rows a command answered with. The status facts are read
    // from the runtime this mode holds — the loop learns every later change from
    // the switch reports this mode sends back — and they are posted first, so the
    // first frame names the session it belongs to. Where the session runs is read
    // once, here, on the blocking pool: the branch read is a subprocess and ref
    // files, and no paint may wait on one.
    let location = read_location(runtime.mcp_caller_cwd().map(std::path::Path::to_path_buf)).await;
    let (post_tx, postings) = std::sync::mpsc::channel::<LoopPosting>();
    post(&post_tx, LoopPosting::Status(location.status(runtime)));

    // The peer lanes the loop serves beside the prompt line. The task-cancel
    // channel has one consumer and the loop is it: a receiver a turn consumed
    // would be gone for the next peer task, so the cancels are routed here, for
    // the whole session.
    let mut peer_tasks = a2a.external_task_rx.take();
    let mut completions = a2a.external_completion_rx.take();
    let mut task_cancels = a2a.task_cancel_rx.take();
    let mut tasks_open = peer_tasks.is_some();
    let mut completions_open = completions.is_some();

    // The loop blocks in a terminal read, so it runs on a thread of its own; the
    // turns run here, on the runtime this session owns across all of them.
    let mut host = tokio::task::spawn_blocking(move || {
        loop_run.run(
            writer,
            start_turn,
            (gate_asks, gate_answers),
            ModeHand {
                selections: selections_hand,
                cancels: cancel_tx,
                switches: switch_rx,
                postings,
            },
            surface,
        )
    });
    let cancel: CancelTx = runtime.bus_handle().cancel().clone();
    let mut turns_open = true;
    let mut selections_open = true;

    loop {
        tokio::select! {
            // A finished host is the loop quitting, and it answers first: it is
            // the one fact no other arm can report.
            biased;
            finished = &mut host => return loop_result(finished),
            request = selections.recv(), if selections_open => {
                let Some(ask) = request else {
                    // The loop's selection hand is gone, so the loop has quit and
                    // the host is one poll away from answering.
                    selections_open = false;
                    continue;
                };
                // One submission is one arm, awaited: a dispatch therefore never
                // overlaps a turn, and a command that arrived mid-turn is served
                // here once that turn settled. The select loop's turn order is the
                // one-rewrite-at-a-time queue.
                match ask {
                    SelectionAsk::Switch(request) => {
                        apply_selection(runtime, &options, request, &switch_tx, &location).await;
                    }
                    SelectionAsk::Theme { name } => {
                        apply_theme(runtime, &mut options, &name, &switch_tx);
                    }
                    SelectionAsk::Command { text } => {
                        serve_command(runtime, &options, &text, &post_tx).await;
                    }
                    SelectionAsk::McpToggle { name, enable } => {
                        toggle_mcp(runtime, &name, enable, &post_tx).await;
                    }
                }
            }
            // A completion is served before a peer task: the precedence the
            // single-turn path defines.
            completion = next_peer(&mut completions), if completions_open => {
                let Some(completion) = completion else {
                    completions_open = false;
                    continue;
                };
                // One render path: the turn's prompt is the completion's own
                // derivation and the model reads the record through the per-turn
                // context. A carried record that does not bind to the task the
                // completion names is refused: no turn runs and no row is drawn
                // from it, so the loop waits for the next source instead.
                let Ok(record) = completion.record() else {
                    log::warn!(
                        "refusing A2A completion for task {}: the carried record does not bind",
                        completion.task_id
                    );
                    continue;
                };
                let mut running = Box::pin(peer_turn_report(
                    runtime,
                    Arc::clone(&drawer),
                    record.prompt_text(),
                    PeerTurn {
                        context: completion.payload_json(),
                        ..PeerTurn::default()
                    },
                    Some(post_tx.clone()),
                ));
                let served = serve_under_loop(
                    &mut running,
                    &mut host,
                    &cancel,
                    &mut task_cancels,
                    &mut prompt_cancels,
                    None,
                )
                .await;
                if let Some(end) = served.ended {
                    return end;
                }
                post(&post_tx, LoopPosting::Turn(served.settled.report));
            }
            task = next_peer(&mut peer_tasks), if tasks_open => {
                let Some(task) = task else {
                    tasks_open = false;
                    continue;
                };
                // The bridge already resolved the context id and built the
                // prompt from it; the session it keys runs this task.
                attach_a2a_context_session(runtime, &task.context_id).await;
                let mut running = Box::pin(peer_turn_report(
                    runtime,
                    Arc::clone(&drawer),
                    task.prompt,
                    PeerTurn {
                        // The turn runs for this peer task, so its spine bracket
                        // carries the id the caller holds in hand, and a cancel
                        // naming that id stops it.
                        task_id: Some(task.task_id.clone()),
                        ..PeerTurn::default()
                    },
                    Some(post_tx.clone()),
                ));
                let served = serve_under_loop(
                    &mut running,
                    &mut host,
                    &cancel,
                    &mut task_cancels,
                    &mut prompt_cancels,
                    Some(&task.task_id),
                )
                .await;
                drop(running);

                // Write back through the one turn→terminal mapping, whichever
                // way the turn ended: a peer is waiting on a state, so a turn the
                // loop's exit cancelled must not strand the task in `Working`.
                if let Some(store) = &a2a.task_store {
                    TaskTerminal::from_result(&served.settled.result).write_terminal(
                        store,
                        runtime.bus_handle().lifecycle(),
                        &task.task_id,
                    );
                }
                if let Some(end) = served.ended {
                    return end;
                }
                post(&post_tx, LoopPosting::Turn(served.settled.report));
            }
            turn = prompts.recv(), if turns_open => {
                let Some(request) = turn else {
                    // The loop's turn start is gone, so the loop has quit and the
                    // host is one poll away from answering.
                    turns_open = false;
                    continue;
                };
                let mut running = Box::pin(turn_report(
                    runtime,
                    Arc::clone(&drawer),
                    request.prompt,
                    Some(post_tx.clone()),
                ));
                let served = serve_under_loop(
                    &mut running,
                    &mut host,
                    &cancel,
                    &mut task_cancels,
                    &mut prompt_cancels,
                    None,
                )
                .await;
                if let Some(end) = served.ended {
                    return end;
                }
                post(&post_tx, LoopPosting::Turn(served.settled));
            }
        }
    }
}

/// Move the loop's cancel requests onto the receiver the select awaits.
///
/// The loop is synchronous and this select is not, so one thread pumps the plain
/// channel it sends on — the same shape the gate's answer pump has. A pump that
/// cannot start is logged and the intake is `None`: the select then never waits on
/// it, and the gesture arms on the surface while nothing is cancelled — never a
/// hang.
fn cancel_intake(
    requests: std::sync::mpsc::Receiver<()>,
) -> Option<tokio::sync::mpsc::UnboundedReceiver<()>> {
    let (requested, intake) = tokio::sync::mpsc::unbounded_channel();
    let pumped = std::thread::Builder::new()
        .name("tty-loop-cancels".to_string())
        .spawn(move || {
            while requests.recv().is_ok() {
                if requested.send(()).is_err() {
                    return;
                }
            }
        });
    match pumped {
        Ok(_detached) => Some(intake),
        Err(err) => {
            log::warn!("the loop's cancel requests are not pumped: no key cancels ({err})");
            None
        }
    }
}

/// The session's drawer: the one item list every row this surface paints is
/// planned from.
///
/// The loop folds the prompt it dispatches into it, and every turn the loop hosts
/// folds the records of that turn into the same list — so the echo and the settled
/// frame are one walk, and no surface composes a gap beside the plan. It paints
/// nowhere: the loop writes the rows the drawer answers.
fn session_drawer<RU: RuntimeAccess>(
    runtime: &RU,
    options: &TtyModeOptions,
    paint: &LoopPaint,
) -> Drawer {
    let view = TranscriptView::new(
        std::io::sink(),
        content_columns(options.is_terminal),
        options.is_terminal,
        options.ui_policy,
        paint.theme,
    );
    let view = match runtime.mcp_caller_cwd() {
        Some(cwd) => view.with_cwd(cwd),
        None => view,
    };
    Arc::new(Mutex::new(view))
}

/// Read where the session runs, off the loop's task.
/// The branch read is a subprocess and a few ref files, so it goes to the blocking
/// pool: the loop's task is the one that paints, and no paint may wait on git.
async fn read_location(cwd: Option<std::path::PathBuf>) -> SessionLocation {
    match tokio::task::spawn_blocking(move || SessionLocation::read(cwd)).await {
        Ok(location) => location,
        Err(join_error) => {
            log::warn!("the session's location read failed: {join_error}");
            SessionLocation::default()
        }
    }
}

/// The mode's result from the loop's own end.
pub(super) fn loop_result(
    outcome: core::result::Result<core::result::Result<(), String>, tokio::task::JoinError>,
) -> Result<Value> {
    match outcome {
        Ok(Ok(())) => Ok(Value::nothing(Span::unknown())),
        Ok(Err(reason)) => Err(Error::Custom(reason)),
        Err(err) => Err(Error::Custom(format!("the tty loop did not finish: {err}"))),
    }
}

// endregion: --- Functions

// region:    --- Trait Implementations

impl StartTurn for TurnStart {
    fn start_turn(&self, request: TurnRequest) {
        if self.requests.send(request).is_err() {
            log::warn!("the session ended before the loop's prompt reached it: no turn runs");
        }
    }
}

impl<W> LoopRun<W> for TerminalLoop
where
    W: Write,
{
    fn run<T>(
        &self,
        writer: W,
        start_turn: T,
        gates: (Receiver<PermissionRecord>, Sender<PermissionRecord>),
        hand: ModeHand,
        paint: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static,
    {
        agnt_tty::run_tty_loop(
            writer,
            (move |request| start_turn.start_turn(request), hand.cancels),
            gates,
            hand.selections,
            hand.switches,
            hand.postings,
            paint,
        )
    }
}

// endregion: --- Trait Implementations
