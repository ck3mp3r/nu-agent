//! TUI and stderr execution modes for the `agent` CLI.
//!
//! These functions drive a built `AgentConversationRuntime` through either the
//! interactive TUI or the stderr renderer. They are the CLI counterpart of the
//! plugin's `mode_execute` module: the plugin feeds them a Nushell `Value`, the
//! CLI feeds them a plain prompt string.

// region:    --- Modules

mod stderr;
mod tui;
mod turn_terminal;

pub use stderr::run_stderr_mode;
pub use tui::run_tui_mode;
pub use turn_terminal::{TaskTerminal, apply_turn_event_to_store, apply_turn_terminal};

// endregion: --- Modules

use std::path::Path;
use std::sync::Arc;

use agnt_a2a::{
    A2aCompletionEvent, AgentCard, InMemoryTaskStore, IncomingTask, Message, Part, PeerCache,
    PeerDiscovery, Role, Task, TaskState,
};
use agnt_runtime::bus::{AgentEvent, AgentTx};
use agnt_runtime::config::{PluginConfig, ResolvedHook};
use agnt_runtime::hooks::{
    HOOK_DRAIN_TIMEOUT, HOOK_EXIT_PAUSE, HookAgentContext, HookProcess, HookSources, NuProcess,
    spawn_agent_hook_runner, spawn_hook_runner,
};
use agnt_runtime::orchestrator::external::{
    ExternalArtifact, ExternalCompletion, ExternalDataContent, ExternalFileContent,
    ExternalMessage, ExternalPart, ExternalRole, ExternalTask, ExternalTaskRecord,
    ExternalTaskState, ExternalTaskStatus, ExternalTaskStore,
};
use agnt_runtime::protocol::contracts::UiMessageSnapshot;
use agnt_runtime::session::management::SessionPersistence;
use tokio::task::JoinHandle;

use crate::error::Result;

// region:    --- Types

/// The process-wide agent lifecycle of one mode run.
///
/// Agent events are per-process, not per-session: one `Started`/`Shutdown` pair
/// per process lifetime, published on a standalone channel created at mode
/// entry. The agent-class hook runner is spawned here, once per process, and
/// skipped entirely when no hook subscribes to an agent-class event.
pub struct AgentLifecycle {
    tx: AgentTx,
    handles: Vec<JoinHandle<()>>,
}

/// Hydration context for TUI transcript replay on session attach.
pub struct TuiHydrationInput {
    pub should_hydrate: bool,
    pub initial_messages: Vec<UiMessageSnapshot>,
    pub last_total_tokens: Option<u64>,
}

/// A2A channels and handles threaded into the interactive modes.
///
/// The CLI default mode never starts an A2A server, so every field is `None`
/// there; the `Default` impl supplies that empty context.
#[derive(Default)]
pub struct A2aContext {
    /// Raw incoming tasks, as the server delivers them.
    pub task_rx: Option<tokio::sync::mpsc::Receiver<IncomingTask>>,
    /// Raw completion notifications, as the client delivers them.
    pub completion_rx: Option<tokio::sync::mpsc::Receiver<A2aCompletionEvent>>,
    pub task_cancel_rx: Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
    pub task_store: Option<Arc<InMemoryTaskStore>>,
    /// Bridged incoming tasks. Filled by [`A2aContext::bridge_a2a_channels`];
    /// the raw `task_rx` has no consumer once this is set.
    pub external_task_rx: Option<tokio::sync::mpsc::Receiver<ExternalTask>>,
    /// Bridged completion notifications.
    pub external_completion_rx: Option<tokio::sync::mpsc::Receiver<ExternalCompletion>>,
    /// Rejection seam over the raw task store, for tasks that cannot run.
    pub(crate) gate: Option<Arc<A2aExternalTaskGate>>,
    /// Handle to the server's mutable AgentCard, for updating on agent switch.
    pub card_handle: Option<Arc<std::sync::RwLock<AgentCard>>>,
    /// Shared peer cache, for updating the self-entry on agent switch.
    pub cache: Option<Arc<PeerCache>>,
    /// The port the A2A server is listening on.
    pub self_port: Option<u16>,
    /// Handle to the discovery implementation, for re-registering mDNS on agent switch.
    pub discovery: Option<Arc<std::sync::Mutex<PeerDiscovery>>>,
    /// The mesh key for mDNS discovery isolation.
    pub mesh_key: Option<String>,
}

/// The runtime's external-task rejection seam over the raw A2A task store.
///
/// A task whose caller already moved it to a running state must reach a
/// terminal state even when no turn can run for it. The loop reports that
/// through this adapter, which transitions the task in the store the server
/// owns.
pub(crate) struct A2aExternalTaskGate(Arc<InMemoryTaskStore>);

/// Extra TUI-mode options bundled to keep `run_tui_mode` under the clippy
/// argument-count limit.
pub struct TuiModeOptions {
    pub a2a: A2aContext,
    pub theme_name: agnt_tui::rendering::theme::ThemeName,
}

// endregion: --- Types

// region:    --- Functions

/// Start the session-class hook runner for the configured hooks.
///
/// Returns the spawned tasks, empty when no hooks are configured — the zero-hook
/// case costs nothing and touches no file. A hook config that fails to resolve
/// is logged and skipped: hooks are observe-only, so a bad entry never blocks
/// the turn. `context` is the agent snapshot every envelope is stamped with.
/// `config_dir` is the directory the config was loaded from: a relative hook
/// script joins it.
pub fn spawn_configured_hooks<P>(
    config: Option<&PluginConfig>,
    sources: HookSources<'_>,
    cwd: &Path,
    config_dir: &Path,
    context: &HookAgentContext,
    process: P,
) -> Vec<JoinHandle<()>>
where
    P: HookProcess + Send + Sync + 'static + Clone,
{
    let hooks = resolve_hooks_or_empty(config, config_dir);
    if hooks.is_empty() {
        return Vec::new();
    }
    log::debug!("Starting {} hook runner(s)", hooks.len());
    spawn_hook_runner(sources, &hooks, cwd, context, process)
}

/// Resolve the configured hooks, or an empty list when the config is absent or
/// fails to resolve.
///
/// Hooks are observe-only, so a bad entry never blocks the turn: the failure is
/// logged and the caller proceeds with no hooks.
fn resolve_hooks_or_empty(config: Option<&PluginConfig>, config_dir: &Path) -> Vec<ResolvedHook> {
    let Some(config) = config else {
        return Vec::new();
    };
    if config.hooks.is_empty() {
        return Vec::new();
    }
    match agnt_runtime::config::resolve_hooks(config, config_dir) {
        Ok(hooks) => hooks,
        Err(e) => {
            log::warn!("Failed to resolve hooks: {e}");
            Vec::new()
        }
    }
}

/// The shutdown reason for a mode result: `ok_reason` on success, `"error"`
/// otherwise.
pub fn shutdown_reason<T, E>(
    result: &core::result::Result<T, E>,
    ok_reason: &'static str,
) -> &'static str {
    if result.is_ok() { ok_reason } else { "error" }
}

/// Run `body` between the process-wide `AgentEvent::Started`/`Shutdown` pair.
///
/// The pair brackets every exit path of `body` — including an early return from
/// a setup failure — so a hook never observes Started alone. `ok_reason` is the
/// shutdown reason on success; a failed body always reports `"error"`.
pub async fn run_with_agent_lifecycle<T, F, Fut>(
    agent_lifecycle: AgentLifecycle,
    ok_reason: &'static str,
    body: F,
) -> Result<T>
where
    F: FnOnce() -> Fut,
    Fut: core::future::Future<Output = Result<T>>,
{
    let result = body().await;
    agent_lifecycle
        .shutdown(shutdown_reason(&result, ok_reason))
        .await;
    agent_lifecycle.drain().await;
    result
}

/// Start the configured hooks with the production [`NuProcess`].
pub fn spawn_configured_hooks_with_nu(
    config: Option<&PluginConfig>,
    sources: HookSources<'_>,
    cwd: &Path,
    config_dir: &Path,
    context: &HookAgentContext,
) -> Vec<JoinHandle<()>> {
    spawn_configured_hooks(config, sources, cwd, config_dir, context, NuProcess)
}

/// Attach the session derived from an A2A `contextId`.
///
/// The session store's key mapping is the runtime's vocabulary: the key is
/// [`external_session_key`](agnt_runtime::orchestrator::external::external_session_key)
/// of the path-hash prefix of the runtime's working directory and the context
/// id. Attaches that session, creating it when it does not exist yet. Logs a
/// warning when the attach fails; the turn still runs against the current
/// session.
pub async fn attach_a2a_context_session<R: SessionPersistence>(runtime: &mut R, context_id: &str) {
    let prefix = agnt_runtime::session::prefix::dir_prefix(runtime.cwd());
    let key = agnt_runtime::orchestrator::external::external_session_key(&prefix, context_id);
    log::info!("A2A context {context_id} -> session {key}");
    if let Err(e) = runtime.attach_session(&key).await {
        log::warn!("Failed to attach A2A context session '{key}': {e}");
    }
}

// endregion: --- Functions

// region:    --- A2aBridge

/// Capacity of each bridged channel.
///
/// The server hands one task to the loop at a time, so this absorbs a burst
/// without back-pressuring a forwarder.
const A2A_BRIDGE_CAPACITY: usize = 64;

impl A2aContext {
    /// Move the raw A2A channels onto the runtime's external-task vocabulary.
    ///
    /// Each forwarder is the only consumer of its raw channel. The task
    /// forwarder forwards the context id the server boundary has already
    /// resolved: the boundary's send handlers mint an absent id (A2A spec
    /// §3.4.1) before they publish, so the bridge never mints one, and the
    /// prompt footer names the same context the loop attaches the session for.
    /// A context without raw channels keeps its bridged fields unset, so the
    /// call is idempotent.
    pub(crate) fn bridge_a2a_channels(&mut self) {
        if let Some(mut raw) = self.task_rx.take() {
            let (tx, rx) = tokio::sync::mpsc::channel(A2A_BRIDGE_CAPACITY);
            tokio::spawn(async move {
                while let Some(incoming) = raw.recv().await {
                    let task_id = incoming.task_id.clone();
                    // The boundary resolves the id before it publishes, so a
                    // carried id is never absent here. A task that carries none
                    // cannot name a session, so it takes the same drop path as
                    // a failed forward instead of minting a detached context.
                    let Some(context_id) = incoming.context_id.clone() else {
                        log::warn!(
                            "A2A task {task_id} carries no context id; dropping it instead of minting one"
                        );
                        break;
                    };
                    let task = ExternalTask {
                        task_id,
                        context_id,
                        prompt: incoming.to_prompt(),
                        message: external_message(&incoming.message),
                        sender_url: incoming.sender_url.clone(),
                        parent_task_id: incoming.parent_task_id.clone(),
                    };
                    if tx.send(task).await.is_err() {
                        break;
                    }
                }
            });
            self.external_task_rx = Some(rx);
        }
        if let Some(mut raw) = self.completion_rx.take() {
            let (tx, rx) = tokio::sync::mpsc::channel(A2A_BRIDGE_CAPACITY);
            tokio::spawn(async move {
                while let Some(event) = raw.recv().await {
                    let completion = ExternalCompletion {
                        task_id: event.task_id().to_string(),
                        prompt: event.to_prompt(),
                        agent_label: event.agent_name.clone(),
                        task: external_task_record(&event.task),
                    };
                    if tx.send(completion).await.is_err() {
                        break;
                    }
                }
            });
            self.external_completion_rx = Some(rx);
        }
        if let Some(store) = &self.task_store {
            self.gate = Some(Arc::new(A2aExternalTaskGate::new(Arc::clone(store))));
        }
    }
}

impl A2aExternalTaskGate {
    /// Adapt `store` to the runtime's external-task rejection seam.
    pub(crate) fn new(store: Arc<InMemoryTaskStore>) -> Self {
        Self(store)
    }
}

/// Project one protocol task into the runtime's record, field for field.
///
/// The bridge is the one place the two vocabularies meet, so this is the one
/// conversion: every field the transport carried reaches the runtime, and no
/// field is dropped to fit a prompt.
fn external_task_record(task: &Task) -> ExternalTaskRecord {
    ExternalTaskRecord {
        id: task.id.clone(),
        context_id: task.context_id.clone(),
        parent_task_id: task.parent_task_id.clone(),
        status: ExternalTaskStatus {
            state: external_task_state(&task.status.state),
            timestamp: task.status.timestamp,
            message: task.status.message.as_ref().map(external_message),
        },
        history: task
            .history
            .as_ref()
            .map(|history| history.iter().map(external_message).collect()),
        artifacts: task.artifacts.iter().map(external_artifact).collect(),
        created_at: task.created_at,
        metadata: task.metadata.clone(),
    }
}

/// Project one protocol message, every part typed.
fn external_message(message: &Message) -> ExternalMessage {
    ExternalMessage {
        role: external_role(&message.role),
        parts: message.parts.iter().map(external_part).collect(),
        message_id: message.message_id.clone(),
        extensions: message.extensions.clone(),
        metadata: message.metadata.clone(),
    }
}

/// Project one protocol artifact, every part typed.
fn external_artifact(artifact: &agnt_a2a::Artifact) -> ExternalArtifact {
    ExternalArtifact {
        artifact_id: artifact.artifact_id.clone(),
        name: artifact.name.clone(),
        parts: artifact.parts.iter().map(external_part).collect(),
        metadata: artifact.metadata.clone(),
    }
}

/// Project one protocol part, keeping its kind and its whole content.
///
/// The wrapper matches the wire's own: a file part carries its content under
/// `file`, a data part under `data`, keyed exactly as the transport keys them.
fn external_part(part: &Part) -> ExternalPart {
    match part {
        Part::Text { text } => ExternalPart::Text { text: text.clone() },
        Part::File { file } => ExternalPart::File {
            file: ExternalFileContent {
                url: file.url.clone(),
                filename: file.filename.clone(),
                media_type: file.media_type.clone(),
            },
        },
        Part::Data { data } => ExternalPart::Data {
            data: ExternalDataContent {
                media_type: data.media_type.clone(),
                schema: data.schema.clone(),
            },
        },
    }
}

/// Project the message author.
fn external_role(role: &Role) -> ExternalRole {
    match role {
        Role::User => ExternalRole::User,
        Role::Agent => ExternalRole::Agent,
    }
}

/// Project the task state, one arm per protocol variant.
fn external_task_state(state: &TaskState) -> ExternalTaskState {
    match state {
        TaskState::Unspecified => ExternalTaskState::Unspecified,
        TaskState::Submitted => ExternalTaskState::Submitted,
        TaskState::Working => ExternalTaskState::Working,
        TaskState::InputRequired => ExternalTaskState::InputRequired,
        TaskState::Completed => ExternalTaskState::Completed,
        TaskState::Failed => ExternalTaskState::Failed,
        TaskState::Canceled => ExternalTaskState::Canceled,
        TaskState::Rejected => ExternalTaskState::Rejected,
        TaskState::AuthRequired => ExternalTaskState::AuthRequired,
    }
}

impl ExternalTaskStore for A2aExternalTaskGate {
    fn reject_task(&self, task_id: &str, reason: &str) -> core::result::Result<(), String> {
        self.0
            .reject_task(task_id, reason)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn is_task_terminal(&self, task_id: &str) -> bool {
        self.0
            .get_task(task_id)
            .map(|task| task.status.state.is_terminal())
            .unwrap_or(false)
    }
}

// endregion: --- A2aBridge

// region:    --- AgentLifecycle

impl AgentLifecycle {
    /// Publish `AgentEvent::Started` and spawn the agent-class hook runner.
    ///
    /// Takes ownership of `agent_tx` so [`drain`](Self::drain) can close the
    /// channel and let the runners finish.
    pub(crate) async fn start<P>(
        agent_tx: AgentTx,
        mode: &str,
        hooks: &[ResolvedHook],
        cwd: &Path,
        context: &HookAgentContext,
        process: P,
    ) -> Self
    where
        P: HookProcess + Send + Sync + 'static + Clone,
    {
        let handles = spawn_agent_hook_runner(&agent_tx, hooks, cwd, context, process);
        log::debug!("Starting {} agent hook runner(s)", handles.len());
        let _ = agent_tx
            .send(AgentEvent::Started {
                mode: mode.to_string(),
            })
            .await;
        Self {
            tx: agent_tx,
            handles,
        }
    }

    /// Publish `AgentEvent::Started` for `mode` with the configured hooks.
    pub async fn start_configured(
        mode: &str,
        config: Option<&PluginConfig>,
        cwd: &Path,
        config_dir: &Path,
        context: &HookAgentContext,
    ) -> Self {
        let hooks = resolve_hooks_or_empty(config, config_dir);
        Self::start(
            AgentTx::new("agent", 16),
            mode,
            &hooks,
            cwd,
            context,
            NuProcess,
        )
        .await
    }

    /// Publish `AgentEvent::Shutdown` with `reason`.
    pub(crate) async fn shutdown(&self, reason: &str) {
        let _ = self
            .tx
            .send(AgentEvent::Shutdown {
                reason: reason.to_string(),
            })
            .await;
    }

    /// Close the agent channel and wait for the spawned runners to finish.
    ///
    /// Returns the number of spawned runners, not the number that completed:
    /// a runner still busy when its wait expires is abandoned. The wait is one
    /// deadline shared by every runner, so N runners never delay exit past
    /// [`HOOK_DRAIN_TIMEOUT`].
    pub(crate) async fn drain(self) -> usize {
        let drained = self.handles.len();
        drop(self.tx);
        let deadline = tokio::time::Instant::now() + HOOK_DRAIN_TIMEOUT;
        for handle in self.handles {
            let _ = tokio::time::timeout_at(deadline, handle).await;
        }
        drained
    }
}

// endregion: --- AgentLifecycle

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/mode/mod.rs"]
mod mode_test;

// endregion: --- Tests
