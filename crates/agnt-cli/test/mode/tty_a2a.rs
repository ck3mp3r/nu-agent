//! The TTY loop's A2A arm: the peer lanes it serves beside the prompt line.

use std::io::Write;

use super::*;

use agnt_runtime::orchestrator::external::ExternalCompletion;
use agnt_runtime::protocol::events::PermissionRecord;
use agnt_tty::policy::UiPolicy;
use agnt_tty::{LoopPosting, LoopStatus};

use crate::mode::tty::TtyModeOptions;
use crate::mode::tty_loop::{LoopRun, ModeHand, PickerCatalogs, StartTurn};

use super::support::*;

// region:    --- Fixtures

/// The rows a settled turn's posting carries, or the reason it settled none.
fn frame(posting: &LoopPosting) -> Result<&Vec<String>> {
    let LoopPosting::Turn(report) = posting else {
        return Err(format!("a settle must be a turn report, got {posting:?}").into());
    };
    report
        .rows
        .as_ref()
        .map_err(|reason| format!("the turn settled no rows: {reason}").into())
}

/// The settled postings of a stream, in arrival order.
fn settles(posted: &[LoopPosting]) -> Vec<&LoopPosting> {
    posted
        .iter()
        .filter(|posting| matches!(posting, LoopPosting::Turn(_)))
        .collect()
}

/// The rows a turn's fold handed the loop while it ran.
fn streamed(posted: &[LoopPosting]) -> usize {
    posted
        .iter()
        .filter(|posting| matches!(posting, LoopPosting::Frame(_)))
        .count()
}

/// A loop script that asks for no turn: it reads what the mode posts until it has
/// read `expected` settled frames, handing every posting over as it arrives.
struct PostingLoop {
    /// How many settled frames the script reads before it quits.
    expected: usize,
    /// Where each posting reaches the test.
    posted: std::sync::mpsc::Sender<LoopPosting>,
}

impl<W: Write> LoopRun<W> for PostingLoop {
    fn run<T>(
        &self,
        _writer: W,
        _start_turn: T,
        _gates: (
            std::sync::mpsc::Receiver<PermissionRecord>,
            std::sync::mpsc::Sender<PermissionRecord>,
        ),
        hand: ModeHand,
        _catalogs: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static,
    {
        let mut settled = 0;
        while settled < self.expected {
            let posting = hand
                .postings
                .recv()
                .map_err(|_| "the mode posted nothing".to_string())?;
            // The mode hands the loop its identity pair at boot. This script reads
            // the postings its test asserts on, so the facts are folded past here
            // and read on their own in the loop's own test.
            if matches!(posting, LoopPosting::Status(_)) {
                continue;
            }
            if matches!(posting, LoopPosting::Turn(_)) {
                settled += 1;
            }
            self.posted
                .send(posting)
                .map_err(|_| "the test dropped its end".to_string())?;
        }
        Ok(())
    }
}

/// A loop script that keeps the first posting it is handed, whatever it is.
struct FirstPostingLoop {
    posted: std::sync::mpsc::Sender<LoopPosting>,
}

impl<W: Write> LoopRun<W> for FirstPostingLoop {
    fn run<T>(
        &self,
        _writer: W,
        _start_turn: T,
        _gates: (
            std::sync::mpsc::Receiver<PermissionRecord>,
            std::sync::mpsc::Sender<PermissionRecord>,
        ),
        hand: ModeHand,
        _catalogs: PickerCatalogs,
    ) -> core::result::Result<(), String>
    where
        T: StartTurn + Send + Sync + 'static,
    {
        let posting = hand
            .postings
            .recv()
            .map_err(|_| "the mode posted nothing".to_string())?;
        self.posted
            .send(posting)
            .map_err(|_| "the test dropped its end".to_string())
    }
}

// endregion:    --- Fixtures

// region:    --- Tests

/// WHEN the loop opens, THEN the mode hands it the identity pair the session runs
/// as, before anything else: the status line is drawn from data the loop never
/// reads for itself.
#[tokio::test]
async fn test_mode_tty_loop_posts_the_identity_pair_first() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let (posted_tx, posted_rx) = std::sync::mpsc::channel();
    let script = FirstPostingLoop { posted: posted_tx };

    // -- Exec
    run_tty_loop_mode(
        &mut runtime,
        options(),
        A2aContext::default(),
        std::io::sink(),
        script,
    )
    .await
    .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check
    assert_eq!(
        posted_rx.try_recv().ok(),
        Some(LoopPosting::Status(LoopStatus::new("test/model", None))),
        "the identity pair is the first thing the loop is handed"
    );
    Ok(())
}

/// WHEN the run is quiet, THEN the identity pair is still posted: `-q` suppresses log
/// rows, not who the session is.
#[tokio::test]
async fn test_mode_tty_loop_posts_the_identity_pair_when_quiet() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let (posted_tx, posted_rx) = std::sync::mpsc::channel();
    let script = FirstPostingLoop { posted: posted_tx };
    let quiet = TtyModeOptions {
        ui_policy: UiPolicy {
            quiet: true,
            ..policy()
        },
        ..options()
    };

    // -- Exec
    run_tty_loop_mode(
        &mut runtime,
        quiet,
        A2aContext::default(),
        std::io::sink(),
        script,
    )
    .await
    .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check
    assert_eq!(
        posted_rx.try_recv().ok(),
        Some(LoopPosting::Status(LoopStatus::new("test/model", None))),
        "a quiet run still names the session it hosts"
    );
    Ok(())
}

/// WHEN a peer task arrives while the loop is open, THEN the turn runs for it —
/// the task's session attached and its id on the spine bracket — its rows are
/// posted as the loop's frame, and the task reaches its terminal state.
#[tokio::test]
async fn test_mode_tty_loop_serves_a_peer_task_as_a_turn() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let store = std::sync::Arc::new(InMemoryTaskStore::default());
    let task = store.create_task(Some("ctx-1".to_string()), None, None);
    store
        .update_status(&task.id, TaskState::Working, None)
        .map_err(|e| format!("{e:?}"))?;
    let (task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (_completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let a2a = A2aContext {
        task_store: Some(std::sync::Arc::clone(&store)),
        ..bridged(task_rx, completion_rx)
    };
    task_tx.send(peer_task(&task.id)).await?;
    let (posted_tx, posted_rx) = std::sync::mpsc::channel();
    let script = PostingLoop {
        expected: 1,
        posted: posted_tx,
    };

    // -- Exec
    run_tty_loop_mode(&mut runtime, options(), a2a, std::io::sink(), script)
        .await
        .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check: the turn's rows streamed to the loop while it ran, its settle
    // carries the frame, and the frame names the peer's prompt.
    let posted = posted_rx.try_iter().collect::<Vec<LoopPosting>>();
    assert!(
        streamed(&posted) > 0,
        "the turn's rows reach the loop while it runs: {posted:?}"
    );
    let settled = settles(&posted);
    let [settled] = settled.as_slice() else {
        return Err(format!("the peer task must settle once, got {settled:?}").into());
    };
    let frame = frame(settled)?;
    assert!(
        frame.iter().any(|row| row.contains("╎ [A2A] hello peer")),
        "the frame carries the peer's prompt: {frame:?}"
    );

    // -- Check: the peer is answered — the task reached its terminal state.
    assert_eq!(
        store
            .get_task(&task.id)
            .map_err(|e| format!("{e:?}"))?
            .status
            .state,
        TaskState::Completed,
        "the task the turn served is written back"
    );
    Ok(())
}

/// WHEN a pending completion and a pending peer task both wait, THEN the
/// completion is served first and each turn posts its own frame: the precedence
/// the single-turn path defines, kept.
#[tokio::test]
async fn test_mode_tty_loop_serves_a_pending_completion_first() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let (task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let a2a = bridged(task_rx, completion_rx);
    task_tx.send(peer_task("task-1")).await?;
    completion_tx.send(peer_completion("remote-1")?).await?;
    let (posted_tx, posted_rx) = std::sync::mpsc::channel();
    let script = PostingLoop {
        expected: 2,
        posted: posted_tx,
    };

    // -- Exec
    run_tty_loop_mode(&mut runtime, options(), a2a, std::io::sink(), script)
        .await
        .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check
    let posted = posted_rx.try_iter().collect::<Vec<LoopPosting>>();
    let settled = settles(&posted);
    let mut frames = Vec::new();
    for posting in &settled {
        frames.push(frame(posting)?);
    }
    assert_eq!(frames.len(), 2, "one frame per served event: {frames:?}");
    assert!(
        frames[0]
            .iter()
            .any(|row| row.contains("[A2A] Task remote-1 by peer: COMPLETED.")),
        "the completion is the first turn served: {frames:?}"
    );
    assert!(
        frames[1]
            .iter()
            .any(|row| row.contains("╎ [A2A] hello peer")),
        "the peer task is served after it: {frames:?}"
    );
    Ok(())
}

/// IF a completion's carried record does not bind to the task it names, THEN no
/// turn runs and no row is drawn from it: the loop falls through to the next
/// source.
#[tokio::test]
async fn test_mode_tty_loop_refuses_an_unbindable_completion() -> Result<()> {
    // -- Setup & Fixtures
    let mut runtime = TranscriptRuntime::new(turn_records());
    let (task_tx, task_rx) = tokio::sync::mpsc::channel(4);
    let (completion_tx, completion_rx) = tokio::sync::mpsc::channel(4);
    let a2a = bridged(task_rx, completion_rx);
    task_tx.send(peer_task("task-1")).await?;
    completion_tx.send(peer_completion("remote-9")?).await?;
    // The second notification names a task its record does not carry.
    let spliced: ExternalCompletion = peer_completion("remote-8")?;
    completion_tx
        .send(ExternalCompletion {
            task_id: "remote-9".to_string(),
            ..spliced
        })
        .await?;
    let (posted_tx, posted_rx) = std::sync::mpsc::channel();
    let script = PostingLoop {
        expected: 2,
        posted: posted_tx,
    };

    // -- Exec
    run_tty_loop_mode(&mut runtime, options(), a2a, std::io::sink(), script)
        .await
        .map_err(|e| format!("the loop session must complete: {e}"))?;

    // -- Check: the bound completion is served, and the spliced one draws nothing.
    let posted = posted_rx.try_iter().collect::<Vec<LoopPosting>>();
    let settled = settles(&posted);
    assert_eq!(
        settled.len(),
        2,
        "the bound completion and the peer task each settle: {posted:?}"
    );
    let completion = frame(settled[0])?;
    assert!(
        completion
            .iter()
            .any(|row| row.contains("[A2A] Task remote-9 by peer: COMPLETED.")),
        "the bound completion ran its turn: {completion:?}"
    );
    let frame = frame(settled[1])?;
    assert!(
        frame.iter().any(|row| row.contains("╎ [A2A] hello peer")),
        "the refused completion left the peer task's turn to run: {frame:?}"
    );
    Ok(())
}

// endregion: --- Tests
