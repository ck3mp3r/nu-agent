//! The turns the loop runs beside itself, and what it hands back.
//!
//! A turn the loop asked for folds into a view that paints nowhere and answers
//! the rows its frame holds; the loop paints them. A turn the mode runs for a peer
//! arrives the same way, through the same drawer, with the peer's own attribution
//! on its spine bracket.
//!
//! Whichever turn is running, the loop keeps reading keys: the turn runs beside
//! it, and the loop's own end — or a task cancel naming the turn — is served on
//! the same select the turn is.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use agnt_runtime::bus::CancelTx;
use agnt_runtime::conversation::contracts::RuntimeAccess;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_tty::LoopPosting;
use agnt_tty::TurnReport;
use nu_protocol::Value;

use crate::error::Result;

use super::super::drain::FrameSink;
use super::super::tty::{Drawer, TurnInput, drain_turn, next_task_cancel, request_cancel};
use super::host::loop_result;

// region:    --- Types

/// A turn the loop runs for a peer.
///
/// A peer task and a completion share the one shape: what the turn's spine
/// bracket carries, and the slot the model reads beside the prompt. A local
/// prompt carries neither.
#[derive(Default)]
pub(super) struct PeerTurn {
    /// The external task this turn runs for, or `None` for a completion.
    pub task_id: Option<String>,
    /// The completion's own payload, handed to the turn's context slot.
    pub context: Option<String>,
}

/// A peer turn's settle: what the turn ended with, and the rows its frame holds.
pub(super) struct PeerSettle {
    /// The turn's own result. The caller maps it to the task's terminal state.
    pub result: Result<Value>,
    /// The rows the loop paints, or the reason it settled none, beside what the
    /// turn's calls reported.
    pub report: TurnReport,
}

/// A turn's settle, and the loop's own end when it quit under the turn.
pub(super) struct Served<T> {
    /// What the turn settled into.
    pub settled: T,
    /// The loop's own result, when it quit before the turn did.
    pub ended: Option<Result<Value>>,
}

// endregion: --- Types

// region:    --- Functions

/// Run one turn for the loop and answer its report.
///
/// The loop owns the surface, so the turn folds into the drawer it is handed — the
/// session's, whose item list already holds the dispatch that started this turn —
/// and hands its rows over as it folds them; the settle answers whatever it has
/// not handed over yet. The loop paints every row above the prompt line it keeps
/// live, and the rows are the ones the single-turn path writes: one drawer, one
/// frame.
pub(super) async fn turn_report<RU>(
    runtime: &mut RU,
    view: Drawer,
    prompt: String,
    frames: FrameSink,
) -> TurnReport
where
    RU: CoreRuntime + RuntimeAccess,
{
    peer_turn_report(runtime, view, prompt, PeerTurn::default(), frames)
        .await
        .report
}

/// Run one turn the loop hosts for a peer, and answer its settle.
///
/// The turn is the single-turn path's, on a surface that paints nowhere: what
/// differs is only what the caller knows about it. A peer task's id reaches the
/// turn's spine bracket unchanged, so a cancel naming it stops this turn, and a
/// completion's payload rides the context slot the model reads beside the
/// prompt.
///
/// The result travels beside the report because a peer task's outcome is written
/// back to the task store, and the rows are what the loop paints.
pub(super) async fn peer_turn_report<RU>(
    runtime: &mut RU,
    view: Drawer,
    prompt: String,
    turn: PeerTurn,
    frames: FrameSink,
) -> PeerSettle
where
    RU: CoreRuntime + RuntimeAccess,
{
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let drained = drain_turn(
        runtime,
        view,
        &cancel_flag,
        TurnInput {
            task_id: turn.task_id,
            prompt,
            context: turn.context,
            ..TurnInput::default()
        },
        frames,
    )
    .await;
    // The same settle the single turn takes, on a surface that paints nowhere:
    // the frame its flush would write is the frame read back as rows, minus the
    // rows the loop already painted as they landed.
    let (result, report) = drained.settle_into_report().await;
    let report = match result.as_ref() {
        Ok(_) => report,
        Err(reason) => TurnReport::new(Err(reason.to_string()), report.usage),
    };
    PeerSettle { result, report }
}

/// Run one turn beside the loop, or end the session when the loop quits under it.
///
/// The turn runs here, on the runtime this session owns, and the loop keeps
/// reading keys beside it. Whichever finishes first decides: a settled turn hands
/// its settle back, and a loop that quits first gets one cooperative cancel, then
/// the turn's own bracket closes before the loop's own result answers.
///
/// `task_cancels` is the server's task-cancel channel, held for the whole session
/// so every peer task turn can be stopped — the channel has one consumer, and the
/// loop is it. A cancel naming this turn's task forwards the same cooperative
/// signal Ctrl+C publishes; a cancel naming any other task names a turn this
/// process is not running.
///
/// `prompt_cancels` is the loop's own cancel hand: the prompt line's `Esc` arm and
/// its empty line's `Enter` both ask for the running turn to stop, and the request
/// reaches the turn here, because this select is the one that is live while a turn
/// runs. A request that was already waiting names a turn that settled before this
/// one started, so it is dropped before the select opens.
pub(super) async fn serve_under_loop<T, F>(
    running: &mut std::pin::Pin<Box<F>>,
    host: &mut tokio::task::JoinHandle<core::result::Result<(), String>>,
    cancel: &CancelTx,
    task_cancels: &mut Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
    prompt_cancels: &mut Option<tokio::sync::mpsc::UnboundedReceiver<()>>,
    task_id: Option<&str>,
) -> Served<T>
where
    F: std::future::Future<Output = T>,
{
    let mut forwarded = false;
    drop_stale(prompt_cancels);
    loop {
        tokio::select! {
            settled = &mut *running => return Served { settled, ended: None },
            finished = &mut *host => {
                // The session ended under the turn. One cooperative cancel stops
                // it and lets the executor's own bracket close it, so nothing
                // keeps running behind the exit.
                request_cancel(cancel).await;
                let settled = running.await;
                return Served {
                    settled,
                    ended: Some(loop_result(finished)),
                };
            }
            requested = next_cancel(&mut *prompt_cancels) => {
                // The loop asked for this turn to stop: the same cooperative signal
                // a task cancel publishes, and the turn's own bracket closes it.
                if requested.is_some() {
                    request_cancel(cancel).await;
                }
            }
            received = next_task_cancel(&mut *task_cancels), if !forwarded => match received {
                Some(id) if task_id == Some(id.as_str()) => {
                    forwarded = true;
                    request_cancel(cancel).await;
                }
                // A cancel for any other task names a turn this process is not
                // running, so there is nothing here to stop.
                Some(id) => log::info!(
                    "dropping task cancel for {id}: this turn runs for {}",
                    task_id.unwrap_or("a local prompt")
                ),
                // The channel closed; the turn keeps running to its own end.
                None => {}
            },
        }
    }
}

/// Hand the loop one posting, and never fail the session when it is gone.
///
/// A posting the loop no longer reads means the loop quit; its own end is the
/// session's answer, so a failed post is logged and nothing else.
pub(super) fn post(posts: &std::sync::mpsc::Sender<LoopPosting>, posting: LoopPosting) {
    if posts.send(posting).is_err() {
        log::warn!("the loop is gone: the posting reached no one");
    }
}

/// Await the next cancel request the prompt line made, or never complete when the
/// intake is gone.
///
/// Returns `None` when the channel is present but closed, and releases the receiver
/// so a caller selecting over this future does not spin on it.
async fn next_cancel(rx: &mut Option<tokio::sync::mpsc::UnboundedReceiver<()>>) -> Option<()> {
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

/// Drop the cancel requests that arrived while no turn was being served.
///
/// The loop asks only while it believes a turn runs, so a request already waiting
/// when this turn opens names the turn before it: publishing it here would stop the
/// new turn for a press meant for the old one.
fn drop_stale(rx: &mut Option<tokio::sync::mpsc::UnboundedReceiver<()>>) {
    if let Some(inner) = rx {
        while inner.try_recv().is_ok() {}
    }
}

/// Await the next peer event, or never complete when no channel is bound.
///
/// Returns `None` when the channel is present but closed, and releases the
/// receiver so a caller selecting over this future does not spin on a closed
/// channel.
pub(super) async fn next_peer<T>(rx: &mut Option<tokio::sync::mpsc::Receiver<T>>) -> Option<T> {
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

// endregion: --- Functions
