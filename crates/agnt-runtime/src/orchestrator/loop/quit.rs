//! The quit arm: one pass that applies what a quit still can, releases what will
//! never answer, and says whether the loop may exit.

use std::time::Duration;

use crate::bus::RequestCancel;
use crate::orchestrator::external::ExternalTaskStore;
use crate::orchestrator::r#loop::SourceChannels;
use crate::orchestrator::stages::{OrchestrationContext, SlashHandler, UiRequestHandler};
use crate::orchestrator::{CompletionBuffer, PendingRewrites};
use agnt_kernel::CompactionSource;
use agnt_kernel::bus::LifecycleEvent;

/// How long quit waits for what it asked to end: the UI responses already on
/// their way, and the terminal row of the sweep it cancelled.
///
/// Quit abandons what it cannot answer, and abandoning a response that is a
/// moment away would drop the effect the user just asked for. The wait is
/// bounded, so a response that never arrives cannot defer the exit.
pub(crate) const QUIT_SETTLE: Duration = Duration::from_millis(50);

/// What the loop does after one quit pass.
pub(crate) enum QuitStep {
    /// Something a quit promised is still in flight: keep looping, and exit
    /// when it arrives.
    Wait,
    /// Nothing is owed: exit.
    Exit,
}

/// The loop state one quit pass reads and moves.
///
/// A struct rather than seven parameters: every field is a distinct piece of
/// loop state the arm writes, and the borrows stay disjoint because the caller
/// reborrows each one.
pub(crate) struct QuitArm<'a, 's, U, Sl, E>
where
    U: UiRequestHandler,
    Sl: SlashHandler,
    E: ExternalTaskStore,
{
    /// The requests a quit may still apply, release, or abandon.
    pub(crate) ui_request: &'a mut U,
    /// The buffered completion's flush runs a prompt through this stage.
    pub(crate) slash: &'a mut Sl,
    /// The response lanes a settle and a fold read.
    pub(crate) sources: &'a mut SourceChannels<'s, E>,
    /// The transcript rewrites the worker still owes.
    pub(crate) pending: &'a mut PendingRewrites,
    /// The transcript rewrite the spine says is running, and the source it
    /// names. The loop derives it from the rows alone.
    pub(crate) sweep: &'a mut Option<CompactionSource>,
    /// The completions waiting for a turn, flushed before the exit.
    pub(crate) pending_completions: &'a mut CompletionBuffer,
    /// Set when the exit waits on something.
    pub(crate) quit_pending: &'a mut bool,
}

impl<U, Sl, E> QuitArm<'_, '_, U, Sl, E>
where
    U: UiRequestHandler,
    Sl: SlashHandler,
    E: ExternalTaskStore,
{
    /// Run one quit pass, and answer for the loop's next step.
    pub(crate) async fn apply(&mut self, ctx: &mut OrchestrationContext<'_>) -> QuitStep {
        // A queued rewrite quit will never run, so it leaves the loop's hands
        // first: taken here, nothing dispatches it afterwards — not even the
        // turn's own end. Its terminal rows go out on every path below, a
        // rewrite the user asked for never ends in silence.
        let queued_compaction = self.pending.compaction.take();
        let queued_uncompaction = self.pending.uncompaction.take();
        if queued_compaction.is_some() || queued_uncompaction.is_some() {
            *self.quit_pending = true;
        }
        if *ctx.worker_active {
            // A turn owns the worker, so no sweep is active and the released
            // rows cannot be read as one.
            ctx.release_queued(queued_compaction, queued_uncompaction);
            // The turn in flight is cancelled, and quit waits for its end, so
            // nothing is abandoned under a running turn.
            *self.quit_pending = true;
            let _ = ctx.cancel.request_cancel().await;
            return QuitStep::Wait;
        }
        // The worker is idle, so a switch that queued under a stale guard
        // applies here — one attempt, before quit reads the pending set.
        self.ui_request.drain_queued(ctx).await;
        if self.ui_request.has_pending() {
            // Responses already on their way land first; what never arrives is
            // abandoned, so quit cannot defer on an entry it will never hear
            // about.
            ctx.settle_ui_responses(self.ui_request, self.sources).await;
            self.ui_request.drain_queued(ctx).await;
        }
        if self.ui_request.has_pending() {
            self.ui_request.abandon_unanswered(ctx).await;
            // Each abandonment answered its entry on that entry's own lane.
            // Folding here releases the surface — the modal, the pickers —
            // before quit breaks, so no wait outlives the loop.
            ctx.fold_ui_responses(
                self.ui_request,
                self.sources.blocking_response_rx,
                self.sources.concurrent_response_rx,
            )
            .await;
        }
        if let Some(source) = *self.sweep {
            // The sweep is running and owns the worker. Quit asks it to stop;
            // the engine's cancel arm answers with its own terminal row, which
            // clears the slot. A sweep that cannot answer is released after one
            // quit window, so the exit never waits on it.
            *self.quit_pending = true;
            let _ = ctx.cancel.request_cancel().await;
            self.settle_compaction().await;
            if self.sweep.is_some() {
                ctx.release_compaction(source);
                *self.sweep = None;
            }
        }
        // The sweep is settled first, so the rows the queued rewrites end with
        // cannot be read as the sweep's own terminal row.
        ctx.release_queued(queued_compaction, queued_uncompaction);
        if !self.pending_completions.is_empty() {
            // Quit does not abandon a buffered completion. Nothing else would
            // run the flush, so start its first turn here and exit when the
            // buffer is empty.
            *self.quit_pending = true;
            ctx.dispatch_pending_completions(self.pending_completions, self.slash, self.ui_request)
                .await;
            return QuitStep::Wait;
        }
        QuitStep::Exit
    }

    /// Wait one quit window for the active sweep's own terminal row.
    ///
    /// The quit arm asks the engine to cancel the sweep; the engine's cancel arm
    /// answers with `CompactionFailed` (the row a stream that never resolves still
    /// gets), and that terminal row is what clears the slot. This reads the spine
    /// for at most [`QUIT_SETTLE`], so a sweep that cannot answer holds the exit for
    /// one window and no longer.
    ///
    /// Rows the loop would otherwise handle are let go: quit is exiting, and the
    /// surface that draws them is exiting with it.
    pub(crate) async fn settle_compaction(&mut self) {
        let _ = tokio::time::timeout(QUIT_SETTLE, async {
            while self.sweep.is_some() {
                match self.sources.lifecycle_rx.recv().await {
                    Ok(
                        LifecycleEvent::CompactionCompleted { .. }
                        | LifecycleEvent::CompactionFailed { .. }
                        | LifecycleEvent::Uncompacted { .. }
                        | LifecycleEvent::UncompactFailed { .. },
                    ) => *self.sweep = None,
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        })
        .await;
    }
}
