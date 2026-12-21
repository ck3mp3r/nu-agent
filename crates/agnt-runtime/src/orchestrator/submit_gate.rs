//! The submit gates: whether a prompt may run a turn yet, and until when it
//! waits for a session input a turn reads.
//!
//! The loop composes the session before some of the inputs a turn reads have
//! landed: the session's plugins load off the startup path, and the MCP connect
//! batch attaches while the loop runs. A prompt submitted in that window is held
//! here, so no turn runs against the catalog a partial load leaves, and each
//! wait is bounded: an input that never lands frees the prompt at its own
//! timeout instead of holding the session.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use agnt_kernel::NoticeKind;
use agnt_kernel::bus::NarrationEvent;

use crate::orchestrator::events::WorkerCommand;
use crate::orchestrator::external::ExternalTaskStore;
use crate::orchestrator::handlers::HeldPrompts;
use crate::orchestrator::stages::{OrchestrationContext, SlashHandler, UiRequestHandler};
use crate::plugin::PluginHost;
use crate::tools::mcp::runtime::McpRuntime;

// region:    --- Constants

/// How long a submitted prompt waits for the session's plugin load before the
/// gate gives up and lets the turn run without the plugins that have not landed.
///
/// The load bounds each plugin's engine work, but not the engine builds, the
/// script parses, or the number of plugins a directory holds, so the wait is
/// bounded here instead: the session's input is never held longer than this.
pub(crate) const PLUGIN_GATE_TIMEOUT: Duration = Duration::from_secs(30);

/// How long a submitted prompt waits for the MCP connect batch before the gate
/// gives up and lets the turn run without the servers that have not connected.
///
/// The connect bounds each server's handshake at its own deadline and connects
/// the enabled set one after another, so the wait allows a batch of several
/// servers before it gives up: a server that never answers never holds a turn.
pub(crate) const MCP_CONNECT_GATE_TIMEOUT: Duration = Duration::from_secs(60);

// endregion: --- Constants

// region:    --- Types

/// Whether a prompt must wait for one session input, and until when.
///
/// One gate per wait per loop: the loop opens it when the input lands, or when
/// the wait gives up, and never closes it again.
#[derive(Debug, Default)]
pub(crate) struct SubmitGate {
    /// The input has not landed: a prompt submitted now waits.
    pending: bool,
    /// The instant the wait gives up, set when a prompt is first held.
    deadline: Option<Instant>,
}

// endregion: --- Types

// region:    --- Constructors

impl SubmitGate {
    /// A gate that holds prompts until the input it waits for lands.
    pub(crate) fn pending() -> Self {
        Self {
            pending: true,
            deadline: None,
        }
    }
}

// endregion: --- Constructors

// region:    --- Accessors

impl SubmitGate {
    /// Whether a prompt submitted now waits for the input this gate names.
    pub(crate) fn is_pending(&self) -> bool {
        self.pending
    }

    /// The instant the wait gives up, once a prompt is held.
    ///
    /// `None` while the gate is open and while nothing has been held yet: a
    /// session nobody submits to pays no deadline.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.deadline
    }
}

// endregion: --- Accessors

// region:    --- Setters

impl SubmitGate {
    /// Hold a prompt: the wait is bounded from now at `timeout`.
    ///
    /// The first held prompt sets the instant; a later one keeps it, so a run
    /// of prompts does not push the give-up further out. An open gate holds
    /// nothing.
    pub(crate) fn hold(&mut self, timeout: Duration) {
        if !self.pending || self.deadline.is_some() {
            return;
        }
        self.deadline = Some(Instant::now() + timeout);
    }

    /// Open the gate: the input landed, or the wait gave up.
    pub(crate) fn release(&mut self) {
        self.pending = false;
        self.deadline = None;
    }

    /// The deadline passed: give the wait up and answer whether it did.
    ///
    /// A gate holding no prompt has no deadline and never expires.
    pub(crate) fn expire(&mut self, now: Instant) -> bool {
        if !self.deadline.is_some_and(|deadline| deadline <= now) {
            return false;
        }
        self.release();
        true
    }
}

// endregion: --- Setters

// region:    --- Waits

impl OrchestrationContext<'_> {
    /// Whether any session input a turn reads has not landed yet.
    pub(crate) fn gates_pending(&self) -> bool {
        self.plugin_gate.is_pending() || self.mcp_connect_gate.is_pending()
    }

    /// Whether a prompt cannot start a turn now: a turn is running, a blocking
    /// request is pending, or a session input a turn reads has not landed.
    pub(crate) fn prompt_blocked<U: UiRequestHandler>(&self, ui_request: &U) -> bool {
        *self.worker_active || ui_request.has_blocking_pending() || self.gates_pending()
    }

    /// Hold a submitted prompt behind every gate still pending: each wait's
    /// deadline starts at the first prompt it holds.
    pub(crate) fn hold_pending_gates(&mut self) {
        self.plugin_gate.hold(PLUGIN_GATE_TIMEOUT);
        self.mcp_connect_gate.hold(MCP_CONNECT_GATE_TIMEOUT);
    }

    /// The earliest instant a held prompt's wait gives up.
    ///
    /// `None` while every gate is open and while nothing has been held yet.
    pub(crate) fn next_gate_deadline(&self) -> Option<Instant> {
        [
            self.plugin_gate.deadline(),
            self.mcp_connect_gate.deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

// endregion: --- Waits

// region:    --- Landings

impl OrchestrationContext<'_> {
    /// The session's plugin load ended: give the host, when one landed, to the
    /// runtime the worker owns, open the gate, and reach the prompts it held.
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
    pub(crate) async fn land_plugin_host<S, U, E>(
        &mut self,
        host: Option<PluginHost>,
        held: &mut HeldPrompts<'_, E>,
        quit_pending: bool,
        slash: &mut S,
        ui_request: &U,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
        E: ExternalTaskStore,
    {
        if let Some(host) = host {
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
        }
        self.plugin_gate.release();
        self.reach_held_prompts(held, quit_pending, slash, ui_request)
            .await;
    }

    /// The background MCP connect handed back its batch: the batch joins the
    /// runtime the worker owns, the gate opens, and the prompts it held are
    /// reached.
    ///
    /// The worker owns the runtime, so the batch reaches it as the command every
    /// dispatch uses. The channel is bounded and the loop never parks on the
    /// worker: a full channel drops the batch and says so.
    pub(crate) async fn land_mcp_connect<S, U, E>(
        &mut self,
        batch: Option<McpRuntime>,
        held: &mut HeldPrompts<'_, E>,
        quit_pending: bool,
        slash: &mut S,
        ui_request: &U,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
        E: ExternalTaskStore,
    {
        if let Some(batch) = batch
            && let Err(e) = self
                .worker_tx
                .try_send(WorkerCommand::AttachMcpConnectBatch(batch))
        {
            log::warn!("the MCP connect batch did not reach the worker: {e}");
        }
        self.mcp_connect_gate.release();
        self.reach_held_prompts(held, quit_pending, slash, ui_request)
            .await;
    }

    /// The wait a held prompt waits behind gave up: name each input that has not
    /// landed, open its gate, and reach the prompts it held, so the input is
    /// never held for something that will not come.
    pub(crate) async fn abandon_expired_gates<S, U, E>(
        &mut self,
        held: &mut HeldPrompts<'_, E>,
        quit_pending: bool,
        slash: &mut S,
        ui_request: &U,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
        E: ExternalTaskStore,
    {
        let now = Instant::now();
        if self.plugin_gate.expire(now) {
            let _ = self.narration.publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: format!(
                    "The plugins are still loading after {}s; the session runs without the plugins that have not landed",
                    PLUGIN_GATE_TIMEOUT.as_secs()
                ),
            });
        }
        if self.mcp_connect_gate.expire(now) {
            let _ = self.narration.publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: format!(
                    "The MCP servers are still connecting after {}s; the session runs without the servers that have not connected",
                    MCP_CONNECT_GATE_TIMEOUT.as_secs()
                ),
            });
        }
        self.reach_held_prompts(held, quit_pending, slash, ui_request)
            .await;
    }

    /// Reach every prompt lane the gates held: the surface prose, the buffered
    /// completions, and the tasks queued from outside the surface.
    pub(crate) async fn reach_held_prompts<S, U, E>(
        &mut self,
        held: &mut HeldPrompts<'_, E>,
        quit_pending: bool,
        slash: &mut S,
        ui_request: &U,
    ) where
        S: SlashHandler,
        U: UiRequestHandler,
        E: ExternalTaskStore,
    {
        let external_task_store = held.external_task_store;
        self.submit_deferred_prompt(&mut held.deferred_prompt, quit_pending, slash, ui_request)
            .await;
        self.dispatch_pending_completions(&mut held.completions, slash, ui_request)
            .await;
        self.dispatch_queued_external_prompt(
            &mut held.external_queue,
            quit_pending,
            slash,
            ui_request,
            external_task_store,
        )
        .await;
    }
}

// endregion: --- Landings
