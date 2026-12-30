//! The aggregate runtime a composition root composes: the value the domain
//! managers fill, the seams it implements, and the helpers its paths share.

// region:    --- Modules

mod accessors;
mod constructors;
mod gate_fill;
mod mcp;
mod model;
mod plugin;
mod seams;
mod session;
mod support;
mod tool_facts;
mod tools;
mod turn;

use support::build_system_preamble;
use tool_facts::publish_tool_permissions;

// endregion: --- Modules

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agnt_kernel::bus::OneshotTx;

use super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use crate::conversation::managers::SessionManager;
use crate::conversation::state::permission::GateTeardown;
use crate::hook::agent_hook::DoomLoopState;
use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;
use crate::tools::closure::ClosureEvaluator;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;

/// Shared pending-permission map for TUI mode: maps request IDs to oneshot senders
/// that unblock the `InteractivePermissionResolver` awaiting a user decision.
pub type PendingPermissions = Arc<Mutex<HashMap<String, OneshotTx<ProtocolPermissionDecision>>>>;

/// Generic agent runtime composed of independent domain managers.
///
/// Each generic parameter is a manager type that owns one domain of state.
/// The concrete infrastructure fields (tokio runtime, MCP state, permissions,
/// session store) remain as named fields because they are not interchangeable.
///
/// Use the `AgentConversationRuntime` type alias for the concrete production type.
pub struct AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    // ── Concrete infrastructure ──────────────────────────────────────────────
    runtime: tokio::runtime::Handle,
    tool_server_handle: rig::tool::server::ToolServerHandle,
    /// The live tool budget handle every registered tool reads. The persona
    /// switch writes its byte cap here, so the next call reads the new value.
    tool_budget: crate::tools::handler::builtin_tool::ToolBudget,
    mcp_state: super::state::mcp::McpState,
    permission_state: super::state::permission::PermissionState,
    engine: Arc<dyn ClosureEvaluator>,
    /// The session's plugin host: the plugins it loaded, and the seams they feed —
    /// the prompt filters, the lifecycle handlers, and the tools it registered.
    /// Its handler lists are empty until the host loads the session's plugins.
    plugin_host: crate::plugin::PluginHost,
    /// The completion signal of a plugin load that runs while the session runs:
    /// the host the load ran on arrives on it, and joins the session when the
    /// loop that drew while it loaded takes it.
    ///
    /// `None` when the mode waited for the load before its first turn, and when
    /// the session never spawned one.
    plugin_load: Option<crate::plugin::PluginLoadSignal>,
    /// The plugins the session's plugin directory declared, in load order: the
    /// rows a surface shows as loading until the load resolves each one.
    plugin_declared: Vec<String>,
    final_session_id: Option<String>,
    cwd: PathBuf,
    /// The resolved application paths.
    ///
    /// Carried from [`RuntimeBuildParams`](crate::conversation::runtime_build::RuntimeBuildParams)
    /// so an agent switch and the hook runners read the persona and config
    /// directories instead of deriving them.
    paths: crate::config::Paths,
    /// Shared pending-decision map for interactive (TUI) mode.
    ///
    /// When `Some`, `execute_turn` constructs an `InteractivePermissionResolver` instead
    /// of the default `PolicyPermissionResolver`. The main thread (orchestrator) holds
    /// a clone of this Arc and calls the map's `remove` + oneshot `send` to unblock the
    /// resolver's awaiting future after the user makes a permission decision.
    ///
    /// `None` in the composed runtime; the interactive surface installs its map
    /// with [`Self::with_decision_source`].
    interactive_pending: Option<PendingPermissions>,
    /// The gate's channel ends, when a surface hosts the runtime and answers its
    /// cards.
    ///
    /// When `Some`, `execute_turn` constructs a `ChannelGatePermissionResolver`
    /// instead of the policy resolver: an `ask` publishes its card on the surface's
    /// channel and the record the surface settles is the answer. `None` keeps the
    /// pre-determined policy, where an `ask` resolves to deny.
    gate_channels: Option<crate::hook::GateChannels>,
    /// Settles the gates still open when this runtime is torn down.
    ///
    /// Built where the runtime takes ownership of the pending map, so its drop
    /// fires with the runtime on every teardown path, a fatal one included. The
    /// guard is a keep-alive owner: nothing reads it, its `Drop` is the point.
    _gate_teardown: Option<GateTeardown>,
    /// Circuit breaker for MCP transport failures. Shared across turns so that
    /// consecutive failures within a session accumulate correctly.
    circuit_breaker: Arc<Mutex<McpCircuitBreaker>>,
    /// Doom loop state shared across turns so that repetitive tool call patterns
    /// are detected even when they span multiple consecutive turns.
    doom_state: Arc<Mutex<DoomLoopState>>,
    /// Assistant-output repetition state shared across turns so that consecutive
    /// text-only completions are detected even when they span multiple turns.
    output_repetition: Arc<Mutex<crate::hook::output_repetition::RepetitionState>>,
    /// Enable/disable the repetition guard (doom-loop + output-repetition
    /// detection). Resolved from config; when `false`, the hook skips all
    /// detector calls.
    repetition_guard: bool,
    /// The compaction trigger's meter, shared across turns: the usage the last
    /// completion reported, the request it answered, and the entry it counted
    /// through. The hook's decision meters the next request with it.
    meter: crate::hook::AnchorMeter,
    /// The session's store-dead latch: set when a session-store open fails, so
    /// the compaction path stops attempting a store it knows is broken. Cleared
    /// by the session switch and by a `run_compaction` that opened the store.
    store_latch: crate::hook::StoreLatch,
    /// The session's cumulative LLM usage: every turn's calls accumulate here,
    /// and the cells reset only when the runtime switches sessions. The
    /// `session_ended` event reports these totals.
    session_usage: crate::hook::TurnUsage,
    /// Shared cancellation bus threaded through the turn pipeline.
    bus: crate::bus::Bus,
    /// The agent snapshot this session publishes its identity from.
    ///
    /// The constructor writes the model identity; `switch_model` and
    /// `switch_agent` refresh both cells from the post-switch state, and the
    /// turn reads the persona slug as the agent name it runs under.
    agent_context: crate::agent_context::AgentContext,
    // ── Domain managers ──────────────────────────────────────────────────────
    provider: Prov,
    tools: Tools,
    session: Sess,
    persona: Persona,
    multi_agent: Multi,
    /// Shared runtime model. The single point of model identity: the agent is
    /// built from this model on every turn. A composition root composes the
    /// runtime with the slot pending, so no model builds on the startup path: a
    /// switch marks it stale and the first use builds it. The compactor shares
    /// this slot's cell by default.
    dyn_model: crate::conversation::state::provider::ModelSlot,
    /// Hook-driven compaction machinery: the compactor with rig's compaction
    /// settings and the spec its summaries are fitted to.
    compaction: crate::conversation::compaction::compactor::NuCompactor,
}

/// Concrete production runtime: all managers use their default state types.
pub type AgentConversationRuntime = AgentRuntime<
    super::state::provider::ProviderState,
    super::state::tool::ToolState,
    crate::conversation::state::memory::MemoryState,
    super::state::persona::PersonaState,
    super::state::multi_agent::MultiAgentState,
>;

// region:    --- Tests

// The test tree reaches these through `use super::*`, the way it reached them
// when this module was one file.
#[cfg(test)]
use crate::protocol::model_switching::ModelSwitching;
#[cfg(test)]
use agnt_kernel::CompactionSource;

#[cfg(test)]
#[path = "../../../test/conversation/runtime.rs"]
mod runtime_test;

/// The plugin journey's harness hand-constructs this runtime, so its tests are
/// declared here, beside the fields they set. The files live in `test/plugin/`.
#[cfg(test)]
#[path = "../../../test/plugin/mod.rs"]
mod plugin_test;

// endregion: --- Tests
