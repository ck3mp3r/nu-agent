//! The loop's dispatch and quit phases, implemented on the context that carries
//! the state they read and move.
//!
//! Each of these read or moved `OrchestrationContext` state to decide behavior —
//! the worker's active slot, the command lane, the concern they publish on — so
//! the context is the owner. The call graph is unchanged: the engine's select
//! arms and the quit arm call the same bodies in the same order.

use std::sync::Arc;

use tokio::sync::mpsc;

use agnt_kernel::bus::{LifecycleEvent, NarrationEvent};
use agnt_kernel::{CompactionRecord, CompactionSource, NoticeKind, SessionRecord};

use crate::bus::RequestCancel;
use crate::orchestrator::events::{UiRequestResponse, WorkerCommand};
use crate::orchestrator::external::{CompletionPrompt, ExternalTaskStore};
use crate::orchestrator::handlers::PendingRewrites;
use crate::orchestrator::r#loop::{
    CancelDisposition, CompletionBuffer, ExternalQueue, QUIT_SETTLE, SourceChannels,
};
use crate::orchestrator::plugin_gate::PLUGIN_GATE_TIMEOUT;
use crate::orchestrator::stages::{
    OrchestrationContext, SessionHandler, SlashHandler, UiRequestHandler,
};
use crate::orchestrator::turn_outcome::TurnResult;
use crate::plugin::PluginHost;

// region:    --- Dispatch

impl OrchestrationContext<'_> {
    /// Dispatch a compaction command to the worker, or queue it if a rewrite is
    /// already in flight or the worker is busy running a turn.
    ///
    /// Manual only: `/compact` is the one source that reaches this path. The
    /// automatic ladder completes its compaction on the turn itself.
    ///
    /// `sweep_active` is the loop's own reading of the spine: the pipeline's
    /// `CompactionStarted` row made a sweep active. The dispatch never writes that
    /// state, so a dispatch that reaches no sweep — the model slot yielded — holds
    /// no slot and the next attempt is free to run.
    pub(crate) async fn dispatch_compaction(
        &mut self,
        source: CompactionSource,
        pending: &mut PendingRewrites,
        sweep_active: bool,
    ) {
        if sweep_active || *self.worker_active {
            // A rewrite is already in flight or the worker is busy running a turn —
            // queue one pending compaction. A newer request replaces the queued
            // one.
            pending.compaction = Some(source);
            return;
        }
        // Worker is idle and no rewrite is in flight — dispatch immediately. The
        // worker runs it synchronously and emits events on the bus; it does not send
        // a `WorkerResult`, so `worker_active` is not set.
        if self
            .worker_tx
            .send(WorkerCommand::RunCompaction { source })
            .await
            .is_err()
        {
            let _ = self.lifecycle.publish(LifecycleEvent::CompactionFailed {
                source,
                message: "Worker channel closed".to_string(),
            });
        }
    }

    /// Dispatch an uncompaction command to the worker, or queue it if a compaction
    /// or uncompaction is already in flight or the worker is busy running a turn.
    ///
    /// Manual only: `/uncompact` is the one source that reaches this path. The
    /// uncompaction shares the compaction-active slot: one transcript rewrite runs
    /// at a time, so a quit is deferred by the same guard for both.
    pub(crate) async fn dispatch_uncompact(
        &mut self,
        source: CompactionSource,
        pending: &mut PendingRewrites,
        sweep_active: bool,
    ) {
        if sweep_active || *self.worker_active {
            // A transcript rewrite is in flight or the worker is busy running a
            // turn — queue one pending uncompaction. A newer request replaces the
            // queued one.
            pending.uncompaction = Some(source);
            return;
        }
        if self
            .worker_tx
            .send(WorkerCommand::RunUncompact { source })
            .await
            .is_err()
        {
            let _ = self.lifecycle.publish(LifecycleEvent::UncompactFailed {
                source,
                message: "Worker channel closed".to_string(),
            });
        }
    }

    /// Apply the UI responses that arrive while a quit settles, then return.
    ///
    /// Only the two response lanes are read: this runs inside the quit arm, so it
    /// starts no turn and dispatches no queued effect. A response that arrives
    /// within [`QUIT_SETTLE`] lands its effect; whatever is still unanswered when
    /// the wait ends is abandoned by the caller, so quit cannot hang on it.
    pub(crate) async fn settle_ui_responses<U, S>(
        &mut self,
        ui_request: &mut U,
        sources: &mut SourceChannels<'_, S>,
    ) where
        U: UiRequestHandler,
        S: ExternalTaskStore,
    {
        let _ = tokio::time::timeout(QUIT_SETTLE, async {
            while ui_request.has_pending() {
                tokio::select! {
                    Some(response) = sources.blocking_response_rx.recv() => {
                        ui_request.handle_blocking_response(response, self).await;
                    }
                    Some(response) = sources.concurrent_response_rx.recv() => {
                        ui_request.handle_concurrent_response(response, self).await;
                    }
                    else => break,
                }
            }
        })
        .await;
    }

    /// Fold every UI response already sitting on the two lanes, without waiting.
    ///
    /// The quit arm calls this after it abandons the entries that never answered:
    /// each abandonment published that entry's substitute answer, so folding here is
    /// what releases the surface — the modal, the picker, the toggle — before the
    /// loop breaks. Nothing is awaited: an empty lane is simply empty, and the
    /// substitute published an instant ago is already queued.
    pub(crate) async fn fold_ui_responses<U>(
        &mut self,
        ui_request: &mut U,
        blocking_response_rx: &mut mpsc::Receiver<UiRequestResponse>,
        concurrent_response_rx: &mut mpsc::Receiver<UiRequestResponse>,
    ) where
        U: UiRequestHandler,
    {
        while let Ok(response) = blocking_response_rx.try_recv() {
            ui_request.handle_blocking_response(response, self).await;
        }
        while let Ok(response) = concurrent_response_rx.try_recv() {
            ui_request.handle_concurrent_response(response, self).await;
        }
    }

    /// Handle a worker turn outcome: clear the active flag, drain queued blocking
    /// requests, dispatch any queued compaction or uncompaction, and honor a
    /// pending quit.
    ///
    /// Returns `true` when the loop should break: a quit was pending, the worker is
    /// now idle, and no buffered completion waits for its turn.
    pub(crate) async fn handle_worker_result<U, Se>(
        &mut self,
        outcome: TurnResult,
        ui_request: &mut U,
        session: &mut Se,
        pending: &mut PendingRewrites,
        quit_pending: &mut bool,
        completions_empty: bool,
    ) -> bool
    where
        U: UiRequestHandler,
        Se: SessionHandler,
    {
        session.handle_outcome(outcome, self).await;
        // Worker is now idle — drain queued blocking requests.
        ui_request.drain_queued(self).await;
        // If a compaction was queued while the worker was busy, run it now. The
        // worker runs it synchronously and emits events on the bus; it does not send
        // a `WorkerResult`, so `worker_active` is not set.
        if let Some(source) = pending.compaction.take()
            && self
                .worker_tx
                .send(WorkerCommand::RunCompaction { source })
                .await
                .is_err()
        {
            let _ = self.lifecycle.publish(LifecycleEvent::CompactionFailed {
                source,
                message: "Worker channel closed".to_string(),
            });
        }
        // An uncompaction queued behind a turn is dispatched the same way.
        if let Some(source) = pending.uncompaction.take()
            && self
                .worker_tx
                .send(WorkerCommand::RunUncompact { source })
                .await
                .is_err()
        {
            let _ = self.lifecycle.publish(LifecycleEvent::UncompactFailed {
                source,
                message: "Worker channel closed".to_string(),
            });
        }
        // If a quit was requested while the worker was active, the worker is now
        // idle, and no completion is still waiting for its turn, exit the loop. A
        // buffered completion defers the exit: it is an intake the loop promised to
        // run, so quitting must not abandon it.
        *quit_pending && !*self.worker_active && completions_empty
    }

    /// Submit prose from the surface, now or once the loop can run it.
    ///
    /// Prose starts a turn, and one turn runs at a time. Prose that arrives while a
    /// turn runs or a blocking request is pending is held and submitted when the
    /// turn ends and the request completes; a second one replaces it. It carries no
    /// attribution: prose submitted by the surface belongs to no external task. A
    /// command never travels this road — it owns no turn, and it arrives already
    /// named by the lane the surface sent it on.
    pub(crate) async fn submit_prompt<S, U>(
        &mut self,
        text: String,
        slash: &mut S,
        ui_request: &U,
        deferred_prompt: &mut Option<String>,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
    {
        // The session's plugin host has not landed yet: a turn now would
        // dispatch on a catalog that excludes the plugins still loading. The
        // prompt is held, with a deadline, and submitted once the host lands or
        // the wait gives up.
        if self.plugin_gate.is_pending() {
            self.plugin_gate.hold();
            *deferred_prompt = Some(text);
            return;
        }
        if *self.worker_active || ui_request.has_blocking_pending() {
            log::warn!("prompt deferred while a turn runs or a blocking request is pending");
            *deferred_prompt = Some(text);
            return;
        }
        slash.handle(text, None, None, self).await;
    }

    /// The session's plugin host landed: give it to the runtime the worker owns,
    /// open the gate, and submit the prompt it held.
    ///
    /// The load published its own facts when it ran, and a surface subscribes to
    /// the facts concern after the loop starts, so the host's records are
    /// announced again here: every subscriber the load's publish preceded reads
    /// what the session now holds.
    ///
    /// The commands the host declared join the registry the submit stage resolves
    /// against, so one its manifest named is dispatchable from here on. A worker
    /// channel that cannot take the host leaves the session running without it,
    /// which the gate's release does not hide: the input is never held for a
    /// command that cannot land.
    pub(crate) async fn land_plugin_host<S, U>(
        &mut self,
        host: PluginHost,
        slash: &mut S,
        ui_request: &U,
        deferred_prompt: &mut Option<String>,
        quit_pending: bool,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
    {
        for fact in host.summary() {
            let _ = self.facts.publish(fact.clone());
        }
        *self.plugin_commands = Arc::new(host.commands().clone());
        if let Err(e) = self
            .worker_tx
            .try_send(WorkerCommand::InstallPluginHost(Box::new(host)))
        {
            log::error!("the plugin host did not reach the worker: {e}");
        }
        self.plugin_gate.release();
        self.submit_deferred_prompt(deferred_prompt, quit_pending, slash, ui_request)
            .await;
    }

    /// The wait for the session's plugin load gave up: say so, open the gate, and
    /// submit the prompt it held, so the input is never held for a load that has
    /// not landed.
    pub(crate) async fn abandon_plugin_load<S, U>(
        &mut self,
        slash: &mut S,
        ui_request: &U,
        deferred_prompt: &mut Option<String>,
        quit_pending: bool,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
    {
        let _ = self.narration.publish(NarrationEvent::SystemMessage {
            kind: NoticeKind::Warning,
            text: format!(
                "The plugins are still loading after {}s; the session runs without the plugins that have not landed",
                PLUGIN_GATE_TIMEOUT.as_secs()
            ),
        });
        self.plugin_gate.release();
        self.submit_deferred_prompt(deferred_prompt, quit_pending, slash, ui_request)
            .await;
    }

    /// Submit a command from the surface, now.
    ///
    /// A command owns no turn, so no gate applies: the stage applies it or queues the
    /// effect it names, and it says so when that effect waits for the running turn.
    /// The stage owns what a command means and refuses an empty one, so this road
    /// adds neither a parse nor a guard of its own.
    pub(crate) async fn submit_command<S>(&mut self, text: String, slash: &mut S)
    where
        S: SlashHandler,
    {
        slash.handle(text, None, None, self).await;
    }

    /// Submit the prompt deferred while a turn ran or a blocking UI request was
    /// pending.
    ///
    /// The prompt is submitted only when the worker is idle, no blocking request
    /// remains pending, and no quit is in flight; otherwise it stays deferred. A
    /// prompt is never discarded, and a quit never starts a new turn.
    pub(crate) async fn submit_deferred_prompt<S, U>(
        &mut self,
        deferred_prompt: &mut Option<String>,
        quit_pending: bool,
        slash: &mut S,
        ui_request: &U,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
    {
        if quit_pending || *self.worker_active || ui_request.has_blocking_pending() {
            return;
        }
        let Some(text) = deferred_prompt.take() else {
            return;
        };
        log::info!("submitting the prompt the loop held");
        slash.handle(text, None, None, self).await;
    }

    /// Dispatch the completion that has waited longest, when the worker is free.
    ///
    /// This is the one site that submits a buffered completion. The buffer drains in
    /// arrival order, one turn per idle cycle, and each turn is unattributed: a
    /// completion reports a REMOTE task, never one a caller handed this agent. The
    /// loop is this completion's accepting boundary, so it also publishes the record
    /// row the surface draws for the turn.
    ///
    /// The guard is the same one the queued external prompt honors, minus the quit:
    /// a running turn and an open blocking request both defer the dispatch. While a
    /// quit is pending the loop is flushing this buffer, so the quit itself no longer
    /// defers — nothing else would run the flush — and the surface prompt and the
    /// external queue keep their own quit early-returns, so no other turn starts
    /// during the quit window.
    pub(crate) async fn dispatch_pending_completions<S, U>(
        &mut self,
        completions: &mut CompletionBuffer,
        slash: &mut S,
        ui_request: &U,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
    {
        if *self.worker_active || ui_request.has_blocking_pending() {
            return;
        }
        let Some(completion) = completions.take_next() else {
            return;
        };
        // The turn this completion queues carries no attribution: its remote task
        // id keys the wait, it never becomes an attribution.
        //
        // The turn's input is the completion's own prompt derivation — the sentence
        // the model reads and the turn's user message holds on replay — and the row a
        // surface draws from the same record is the drawer's own. Nothing here
        // renders a row and nothing downstream re-parses this text.
        //
        // A carried record that does not bind to the task the completion names is
        // refused here: an id that names another task, or a message id that names a
        // task, would make the prompt and the payload unattributable. Nothing is
        // published and no turn runs for it.
        let record = match completion.record() {
            Ok(record) => record,
            Err(refusal) => {
                log::warn!(
                    "refusing A2A completion for task {}: {refusal}",
                    completion.task_id
                );
                return;
            }
        };
        let _ = self.stream.publish(SessionRecord::A2aTask(record.clone()));
        slash
            .handle(record.prompt_text(), None, completion.payload_json(), self)
            .await;
    }

    /// Dispatch the next prompt the loop holds for a turn, when the worker is free.
    ///
    /// One turn runs at a time: the queue drains in arrival order, and an entry is
    /// dispatched only when no turn and no blocking request is pending. A cancel
    /// that arrived before the task's turn began is honoured the moment it begins,
    /// and an entry whose store row is already terminal is skipped: its caller ended
    /// the task before the dispatch reached it, so no turn can observe the cancel.
    pub(crate) async fn dispatch_queued_external_prompt<S, U, E>(
        &mut self,
        queue: &mut ExternalQueue,
        quit_pending: bool,
        slash: &mut S,
        ui_request: &U,
        external_task_store: Option<&Arc<E>>,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
        E: ExternalTaskStore,
    {
        if quit_pending || *self.worker_active || ui_request.has_blocking_pending() {
            return;
        }
        // A cancel reaches the store before its signal reaches this loop, so the
        // task is terminal before its turn begins and the cancel this dispatch would
        // publish has no subscriber yet. Skip the ended entry instead of running a
        // turn for work the caller already gave up on, and reach the next prompt in
        // the same idle cycle. The cancel that waited for this task stops nothing
        // now: the queue drops it, so a later turn for the same id carries none.
        let entry = loop {
            let Some(entry) = queue.take_next() else {
                return;
            };
            if !external_task_store.is_some_and(|store| store.is_task_terminal(&entry.task_id)) {
                break entry;
            }
            log::warn!(
                "external task {} is already terminal in its store; skipping its turn",
                entry.task_id
            );
            queue.abandon_awaited_cancel(&entry.task_id);
        };
        slash
            .handle(entry.prompt, Some(entry.task_id.clone()), None, self)
            .await;
        if !*self.worker_active {
            // The prompt ran no turn (a slash command): nothing is in flight for it,
            // and the queue is free to reach the next prompt.
            return;
        }
        // The turn begins: the queue binds it, and a cancel that waited for this
        // task is honoured here, once, by the turn it named.
        if queue.begin_turn(entry.task_id) {
            let _ = self.cancel.request_cancel().await;
        }
    }

    /// Handle an external (A2A) task cancellation.
    ///
    /// The queue owns where the cancel lands: it stops the task's in-flight turn
    /// now, or holds the cancel until that task's own turn begins.
    pub(crate) async fn handle_external_cancel(
        &mut self,
        task_id: String,
        queue: &mut ExternalQueue,
    ) {
        if queue.cancel(task_id) == CancelDisposition::StopsInFlight {
            let _ = self.cancel.request_cancel().await;
        }
    }
}

// endregion: --- Dispatch

// region:    --- Quit

impl OrchestrationContext<'_> {
    /// Publish the terminal rows of the rewrites quit took out of the queue.
    ///
    /// The two are one call because every quit path releases what it took: the
    /// rows go out whether the worker was busy, whether a sweep was settled, or
    /// whether the queue was all quit owed.
    pub(crate) fn release_queued(
        &mut self,
        queued_compaction: Option<CompactionSource>,
        queued_uncompaction: Option<CompactionSource>,
    ) {
        if let Some(source) = queued_compaction {
            self.release_compaction(source);
        }
        if let Some(source) = queued_uncompaction {
            self.release_uncompaction(source);
        }
    }

    /// Publish the terminal rows of a compaction quit releases instead of running.
    ///
    /// Both lanes carry it: the stream row is what a folding consumer reads and the
    /// surface draws, and the spine row is what an ordered consumer folds as the
    /// sweep's end.
    pub(crate) fn release_compaction(&mut self, source: CompactionSource) {
        let message = "Compaction abandoned at quit".to_string();
        let _ = self
            .stream
            .publish(SessionRecord::Compaction(CompactionRecord::Failed {
                source,
                message: message.clone(),
            }));
        let _ = self
            .lifecycle
            .publish(LifecycleEvent::CompactionFailed { source, message });
    }

    /// Publish the terminal rows of an uncompaction quit releases instead of
    /// running: the footer warning the refusal draws, and the spine row that ends
    /// the undo.
    fn release_uncompaction(&mut self, source: CompactionSource) {
        let message = "Uncompaction abandoned at quit".to_string();
        // The refusal is footer feedback: it narrates and is never persisted.
        let _ = self.narration.publish(NarrationEvent::SystemMessage {
            kind: NoticeKind::Warning,
            text: format!("Nothing undone: {message}"),
        });
        let _ = self
            .lifecycle
            .publish(LifecycleEvent::UncompactFailed { source, message });
    }
}

// endregion: --- Quit
