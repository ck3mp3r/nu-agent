//! The session manager's types: the live session, its channel hands, the
//! runtime-builder seam, the client filesystem state, and the manager itself.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex as StdMutex};

use agent_client_protocol::v1::schema::{FileSystemCapabilities, StopReason};
use agent_client_protocol::{Client, v1::ConnectionTo};
use agnt_runtime::bus::{Bus, CancelTx, Control, DispositionsTx, Lifecycle, Narration, Stream};
use agnt_runtime::config::ModelsCache;
use agnt_runtime::config::Paths;
use agnt_runtime::conversation::runtime::AgentConversationRuntime;
use agnt_runtime::plugin::SessionObserver;
use agnt_runtime::session::RigStoreConfig;
use agnt_runtime::tools::mcp::runtime::McpRuntime;
use chrono::{DateTime, Utc};
use tokio::sync::Mutex as AsyncMutex;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::error::Result;
use crate::runtime::{AcpRuntimeParams, build_acp_runtime};

/// How a prompt turn ended, as the ACP layer sees it.
///
/// This is the ACP boundary's own vocabulary: the turn's
/// [`TurnEnd`](agnt_runtime::conversation::turn::TurnEnd) carries the executor's
/// classification, and the session maps its variant onto the stop category the
/// ACP client is told about. No message text is inspected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopCategory {
    /// The turn finished normally.
    Completed,
    /// The client cancelled the turn via `session/cancel`.
    Cancelled,
    /// The model hit its output-token ceiling.
    MaxTokens,
    /// The turn hit the configured tool-turn limit.
    MaxTurns,
}

impl StopCategory {
    /// The ACP stop reason reported to the client for this category.
    pub(crate) fn stop_reason(&self) -> StopReason {
        match self {
            Self::Completed => StopReason::EndTurn,
            Self::Cancelled => StopReason::Cancelled,
            Self::MaxTokens => StopReason::MaxTokens,
            Self::MaxTurns => StopReason::MaxTurnRequests,
        }
    }
}

/// One live ACP session.
///
/// The session is shared behind an `Arc`, so `cancel()` can reach the bus and
/// the cancel flag without taking the runtime lock that an in-flight turn
/// holds. Only the runtime is behind a mutex.
pub struct AcpSession {
    pub(super) id: String,
    pub(super) cwd: PathBuf,
    pub(super) created_at: DateTime<Utc>,
    pub(super) cancel_requested: Arc<AtomicBool>,
    pub(super) bus: Bus,
    pub(super) runtime: Arc<AsyncMutex<AgentConversationRuntime>>,
    /// The session's cumulative LLM usage, shared with the runtime's cells.
    ///
    /// Held here so the close/delete paths can report it without taking the
    /// runtime lock an in-flight turn holds.
    pub(super) usage: agnt_runtime::hook::TurnUsage,
    /// The observer task subscribed to the session's own bus, when its plugins
    /// declared a session-class capability.
    ///
    /// Behind its own mutex for the reason the agent-class one is: the close path
    /// takes it without the runtime lock an in-flight turn holds.
    pub(super) session_observer: StdMutex<Option<SessionObserver>>,
    /// The observer task subscribed to the process-wide agent channel, when the
    /// session's plugins declared an agent-class capability.
    ///
    /// Behind its own mutex so the close path can take it without the runtime
    /// lock an in-flight turn holds.
    pub(super) agent_observer: StdMutex<Option<JoinHandle<()>>>,
    /// The background MCP connect's receiving end, when the session spawned one.
    ///
    /// The session owns it, not the mode: the connect is session state. The
    /// first prompt takes it once and folds the batch into the runtime before
    /// its turn runs; a later prompt finds it gone and waits for nothing.
    /// Behind its own mutex so the take never blocks on the runtime lock an
    /// in-flight turn holds.
    pub(super) mcp_connect: StdMutex<Option<mpsc::Receiver<McpRuntime>>>,
}

/// The channel hands of one live ACP session.
///
/// A caller that publishes to or subscribes to a session channel takes the one
/// it needs; the session's bus stays private to the session.
pub struct SessionChannels<'a> {
    pub stream: &'a Stream,
    pub dispositions: &'a DispositionsTx,
    pub narration: &'a Narration,
    pub lifecycle: &'a Lifecycle,
    pub control: &'a Control,
    pub cancel: &'a CancelTx,
}

impl AcpSession {
    /// The working directory the session was created with.
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// The session's channel hands, reachable without locking the runtime.
    pub fn channels(&self) -> SessionChannels<'_> {
        SessionChannels {
            stream: self.bus.stream(),
            dispositions: self.bus.dispositions(),
            narration: self.bus.narration(),
            lifecycle: self.bus.lifecycle(),
            control: self.bus.control(),
            cancel: self.bus.cancel(),
        }
    }

    /// The session's cumulative LLM usage, readable without the runtime lock.
    pub(crate) fn usage(&self) -> agnt_runtime::hook::TurnUsageTotals {
        self.usage.totals()
    }

    /// End the session's plugins: the session-class beats land first, then the
    /// agent stop's release, then both observer tasks end.
    pub(crate) async fn end_plugins(&self) {
        let deadline = tokio::time::Instant::now() + agnt_runtime::plugin::PLUGIN_DRAIN_TIMEOUT;
        self.drain_session_observer(deadline).await;
        self.runtime.lock().await.shutdown_plugins().await;
        let observer = self
            .agent_observer
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take();
        if let Some(observer) = observer {
            let _ =
                tokio::time::timeout(agnt_runtime::plugin::PLUGIN_DRAIN_TIMEOUT, observer).await;
        }
    }

    /// Ask the session-class observer to deliver what is queued and end, awaited
    /// until `deadline`.
    ///
    /// The connection publishes its agent stop after this, so the beats queued
    /// behind the session's own turn are never abandoned behind the release.
    pub(crate) async fn drain_session_observer(&self, deadline: tokio::time::Instant) {
        let observer = self
            .session_observer
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .take();
        if let Some(observer) = observer {
            observer.drain(deadline).await;
        }
    }
}

/// Builds the conversation runtime of one ACP session.
///
/// The ACP boundary owns this seam so a session manager can be driven with a
/// substitute runtime builder without changing the production path, which
/// builds through [`build_acp_runtime`].
pub trait RuntimeBuilder: Send + Sync {
    /// Build the runtime for `params`, and hand back the receiving end of the
    /// background MCP connect the build spawned, if any.
    fn build(
        &self,
        params: AcpRuntimeParams,
    ) -> impl Future<Output = Result<(AgentConversationRuntime, Option<mpsc::Receiver<McpRuntime>>)>>
    + Send;
}

/// Production [`RuntimeBuilder`]: builds the runtime from config.toml.
pub struct DefaultRuntimeBuilder;

impl RuntimeBuilder for DefaultRuntimeBuilder {
    async fn build(
        &self,
        params: AcpRuntimeParams,
    ) -> Result<(AgentConversationRuntime, Option<mpsc::Receiver<McpRuntime>>)> {
        build_acp_runtime(params).await
    }
}

/// The ACP client's filesystem capabilities and the connection that reaches it.
///
/// Captured from the `initialize` request. A session runtime uses it to route
/// file reads and writes through the client instead of the local filesystem.
#[derive(Clone)]
pub struct ClientFsState {
    /// The connection back to the client, used to send `fs/*` requests.
    pub connection: ConnectionTo<Client>,
    /// The filesystem capabilities the client advertised at `initialize`.
    pub capabilities: FileSystemCapabilities,
}

/// Registry of the live sessions of one ACP connection.
///
/// Every session shares `rig`, so a session opened here can later be resumed
/// from the same store by another connection. The map itself is behind a plain
/// mutex that is only ever held for a lookup or an insert — never across an
/// await — so a long-running turn cannot block `cancel()`.
pub struct AcpSessionManager<R: RuntimeBuilder> {
    pub(super) sessions: StdMutex<HashMap<String, Arc<AcpSession>>>,
    /// How the rig-memory store of a session is made. The agent writes its
    /// conversation there, so `session/load` and `session/resume` read it.
    pub(super) rig: RigStoreConfig,
    /// The resolved application paths: the config file every session runtime is
    /// built from, and the persona directory.
    pub(super) paths: Paths,
    /// The grammar stores every session's AST tools run against. The process
    /// assembles them once at serve time, beside `paths`.
    pub(super) grammar_stores: Arc<agnt_runtime::tools::handler::tree_sitter::GrammarStores>,
    pub(super) runtime_handle: tokio::runtime::Handle,
    pub(super) runtime_builder: R,
    pub(super) models_cache: Option<Arc<ModelsCache>>,
    pub(super) client_fs: Arc<StdMutex<Option<ClientFsState>>>,
    pub(super) agent_name: Option<String>,
    /// The process-wide agent channel every session's plugins subscribe to. It is
    /// created once at serve time, so it lives here rather than on a session.
    pub(super) agent_tx: Option<agnt_runtime::bus::AgentTx>,
}
