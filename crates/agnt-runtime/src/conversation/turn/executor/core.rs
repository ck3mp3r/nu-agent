//! Owns the logic for executing a single agent turn: building the rig agent,
//! dispatching through the hook, handling cancel paths, and persisting results.
//!
//! Extracted from `AgentConversationRuntime::execute_turn` to give it a single
//! responsibility. `AgentConversationRuntime` constructs a `TurnExecutor` and delegates.

/// Statement appended to the user-facing error when steering is exhausted and
/// the provider returned no partial output. The partial response text is not
/// carried in the error path, so this explicit no-output statement satisfies
/// the exhausted-steering contract.
pub const NO_OUTPUT_STATEMENT: &str = "No output was produced.";

/// User-facing notice published when the executor converts a repetition stop
/// into a steering retry (Path A or Path C). The steering itself rides
/// memory, so without this notice the retry is invisible and the user only
/// sees the eventual terminal stop.
pub const REPETITION_STEERING_NOTICE: &str =
    "Repetition guard steering the model to try a different approach...";

/// User-facing marker published when the user cancels a turn. The TUI renders
/// it as a brief status-bar marker rather than a transcript block. The turn's
/// completed work is kept in the session log, so the stop was deliberate and
/// nothing already done was lost.
pub(crate) const TURN_STOPPED_NOTICE: &str = "Turn stopped";

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use nu_protocol::{Span, Value};

use crate::bus::Bus;
use crate::config::Config;
use crate::conversation::compaction::compactor::NuCompactor;
use crate::conversation::managers::SessionManager;
use crate::conversation::state::permission::GateTeardown;
use crate::conversation::turn::TurnFailure;
use crate::hook::agent_hook::DoomLoopState;
use crate::hook::output_repetition::RepetitionState;
use crate::hook::permission_resolver::AsyncPermissionResolver;
use crate::hook::turn_usage::TurnUsage;
use crate::session::CachedMemory;
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;
use crate::types::ToolDefinition;

/// Outcome of `TurnExecutor::execute` — either a completed turn whose results
/// have been persisted and whose UI events have been emitted, or an early-exit
/// value (cancelled / error) that the caller can return directly.
#[derive(Debug)]
pub enum ExecuteOutcome {
    /// The turn completed normally. The delegate should evaluate auto-compaction
    /// and then build the final `Value` using `build_response`.
    Completed,
    /// Early exit — the caller should return the contained `Value` directly.
    /// Used for cancellation paths where a minimal response is returned.
    EarlyReturn(Value),
}

/// Bundles the per-turn input parameters for `TurnExecutor::execute`.
pub struct ExecuteInput {
    pub prompt: String,
    pub preamble: Option<String>,
    /// The text the session's prompt filters composed for this turn, `None`
    /// when no filter answered.
    ///
    /// It rides the turn, never the system block: the executor emits it as the
    /// leading text part of the turn's user message, so the system block's bytes
    /// hold from turn to turn and the provider's prefix cache survives.
    pub augmentation: Option<String>,
    /// The turn's per-turn context, `None` when the dispatch handed the turn
    /// none.
    ///
    /// Like the augmentation it rides the turn, never the system block: the
    /// executor appends it as the user message's last text part, after the
    /// prompt part.
    pub context: Option<String>,
    pub span: Span,
    /// The external task that queued this prompt, or `None` for a user submit.
    ///
    /// The executor publishes it as the turn's own spine attribution, so the
    /// bracket around the turn is published once, by the layer that measures it.
    pub task_id: Option<String>,
}

/// The turn's prompt as the retry loop carries it: the text to send, the system
/// preamble the request runs under, the text the session's prompt filters
/// composed for the turn, and the turn's per-turn context.
///
/// The loop rebuilds each attempt's request from these four, so they travel as
/// one value rather than as loose parameters.
#[derive(Clone)]
pub(super) struct TurnPrompt {
    pub prompt: String,
    pub preamble: Option<String>,
    pub augmentation: Option<String>,
    pub context: Option<String>,
}

/// Data captured during a completed turn, used by `build_response` to construct
/// the final `Value`. Allows the response to be built after the executor's
/// borrows are released (so the delegate can run compaction in between).
pub struct TurnResponseData {
    pub text: String,
    pub usage: rig::completion::request::Usage,
    pub has_session: bool,
}

/// Groups the tool infrastructure fields always passed through to TurnContext.
#[derive(Clone)]
pub struct ToolInfra {
    pub closure_registry: Arc<ClosureRegistry>,
    pub mcp_registry: Arc<McpToolRegistry>,
    pub tool_server_handle: rig::tool::server::ToolServerHandle,
    pub visible_tool_definitions: Vec<ToolDefinition>,
    pub circuit_breaker: Arc<Mutex<McpCircuitBreaker>>,
    pub doom_state: Arc<Mutex<DoomLoopState>>,
    /// Session-scoped assistant-output repetition state, shared across turns and
    /// caller retries so consecutive text-only completions accumulate across
    /// executor attempts.
    pub output_repetition: Arc<Mutex<RepetitionState>>,
    /// Enable/disable the repetition guard (doom-loop + output-repetition
    /// detection). Passed through to the hook chain.
    pub repetition_guard: bool,
    /// The compaction trigger's meter, shared across turns: the usage the last
    /// completion reported, the request it answered, and the entry it counted
    /// through. Read by the hook's decision and the model-switch gate.
    pub meter: crate::hook::AnchorMeter,
    /// The turn's LLM usage, accumulated by the hook chain as each call
    /// completes. Created per turn; read when the turn-completed event is
    /// published.
    pub turn_usage: TurnUsage,
    /// The session's cumulative LLM usage. Shared across turns; the chain adds
    /// every call into it, and it resets only when the runtime switches
    /// sessions.
    pub session_usage: TurnUsage,
    /// Shared cancellation bus threaded through the turn pipeline.
    pub bus: Bus,
    /// The session working directory. The hook chain reads it to build the
    /// argument-sourced preview for a call the turn stopped before it ran.
    pub cwd: PathBuf,
    /// The store-dead latch, shared with the hook chain: the clean refusal text
    /// once the session store could not be opened, `None` while it opens. The
    /// runtime clears it when the session changes.
    pub store_latch: crate::hook::StoreLatch,
    /// The summary this turn asked a side-call for, waiting for the between-runs
    /// splice. Created per turn, so the executor can read it after the run and no
    /// other turn sees it.
    pub pending_summary: crate::hook::chain::PendingSummary,
}

impl ToolInfra {
    /// The doom-loop state, recovered if a detector panicked mid-record.
    pub(crate) fn lock_doom_state(&self) -> MutexGuard<'_, DoomLoopState> {
        self.doom_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The output-repetition state, recovered if a detector panicked.
    pub(crate) fn lock_output_repetition(&self) -> MutexGuard<'_, RepetitionState> {
        self.output_repetition
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct TurnExecutor<'a, S: SessionManager> {
    pub config: &'a Config,
    pub memory_state: &'a mut S,
    pub tool_infra: ToolInfra,
    /// The model this turn's agent is built from, taken from the runtime's
    /// slot for this turn and cloned into `TurnConversation`. A switch rebuilds
    /// the slot; the turn keeps the model it already took.
    pub dyn_model: Arc<Mutex<rig::DynModel<rig::operation::Completion>>>,
    /// Hook-driven compaction machinery: the compactor with rig's compaction
    /// settings and the spec its summaries are fitted to.
    pub compaction: NuCompactor,
    /// Stored after a completed turn so the delegate can extract it for response formatting.
    pub(super) response_data: Option<TurnResponseData>,
    /// The persona slug the runtime had loaded, empty when none was loaded.
    /// The settled turn records it as its agent.
    pub agent: String,
    /// The A2A completion record the turn's dispatch carried, when it carried
    /// one: the record the settle writes as the turn's `a2a_tasks` fact.
    ///
    /// The dispatch payload is parsed once at the runtime boundary and rides
    /// here as data, so neither the settled turn nor the recovery parses text
    /// to find it.
    pub(crate) a2a_task: Option<agnt_kernel::A2aTaskRecord>,
    /// Settles the gates this turn leaves open when it ends.
    ///
    /// The gate's `Drop` fires at the turn's scope exit on every path — the
    /// wrapper's cancel race and the stream's grace break drop the resolver
    /// future that would have settled its wait. The guard publishes one
    /// `Cancelled` per entry still parked on the map at that moment; an entry
    /// a cooperative settle removed first publishes nothing. The guard is a
    /// keep-alive owner: nothing reads it, its `Drop` is the point.
    pub(crate) _gate_teardown: Option<GateTeardown>,
}

impl<'a, S> TurnExecutor<'a, S>
where
    S: SessionManager<
            Memory = crate::conversation::state::memory::MemoryOf,
            InnerMemory = CachedMemory,
        >,
{
    pub fn new(
        config: &'a Config,
        memory_state: &'a mut S,
        tool_infra: ToolInfra,
        dyn_model: Arc<Mutex<rig::DynModel<rig::operation::Completion>>>,
        compaction: NuCompactor,
    ) -> Self {
        Self {
            config,
            memory_state,
            tool_infra,
            dyn_model,
            compaction,
            response_data: None,
            agent: String::new(),
            a2a_task: None,
            _gate_teardown: None,
        }
    }

    /// Carry the completion record the turn's dispatch handed it.
    ///
    /// A retry is still the same turn, so every attempt carries the record and
    /// the settle records it once, with the turn.
    pub(crate) fn with_a2a_task(mut self, a2a_task: Option<agnt_kernel::A2aTaskRecord>) -> Self {
        self.a2a_task = a2a_task;
        self
    }

    /// The persona slug the runtime had loaded when the turn runs.
    ///
    /// Empty means no persona was loaded. The settled turn records it.
    pub fn with_agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = agent.into();
        self
    }

    /// Settle the gates the turn leaves open, when it ends.
    ///
    /// The guard rides the turn's scope, so its `Drop` fires however the turn
    /// ends: the cancelled tail, an early return, or a failure that unwinds
    /// through `?`. `None` means this turn has no interactive gates to settle.
    pub(crate) fn with_gate_teardown(mut self, gate_teardown: Option<GateTeardown>) -> Self {
        self._gate_teardown = gate_teardown;
        self
    }

    /// Extract the response data captured during `execute`. Returns `None` if
    /// `execute` was not called or did not complete normally.
    pub fn take_response_data(&mut self) -> Option<TurnResponseData> {
        self.response_data.take()
    }

    /// Execute the turn: dispatch through the provider visitor, handle cancellation
    /// paths, persist messages, and emit UI events. Returns `ExecuteOutcome::Completed`
    /// on success (caller should then evaluate compaction and call `build_response`),
    /// or `ExecuteOutcome::EarlyReturn(value)` for cancellation paths, or the typed
    /// [`TurnFailure`] that classifies a failed turn.
    pub(crate) async fn execute<P: AsyncPermissionResolver>(
        &mut self,
        input: ExecuteInput,
        permission_resolver: P,
        final_session_id: Option<&str>,
    ) -> Result<ExecuteOutcome, Box<TurnFailure>> {
        // The turn's wall-clock span starts here: the turn-completed event
        // reports it as `duration_ms`.
        let turn_started = std::time::Instant::now();
        let prompt = TurnPrompt {
            prompt: input.prompt,
            preamble: input.preamble,
            augmentation: input.augmentation,
            context: input.context,
        };
        let span = input.span;
        let task_id = input.task_id;
        // The spine's opening row: one publisher brackets the turn, and the
        // attribution travels with the command that started it.
        let _ = self.tool_infra.bus.lifecycle().publish(
            agnt_kernel::bus::LifecycleEvent::TurnStarted {
                prompt: prompt.prompt.clone(),
                task_id: task_id.clone(),
            },
        );
        let conversation_id = if let Some(session_id) = final_session_id {
            session_id.to_string()
        } else {
            // No session: use transient ID based on timestamp
            format!(
                "transient-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis()
            )
        };

        // Save tool definitions for retry (std::mem::take consumes them on each attempt)
        let saved_tool_definitions = self.tool_infra.visible_tool_definitions.clone();

        let visitor_result = self
            .run_retry_loop(
                prompt.clone(),
                conversation_id,
                saved_tool_definitions,
                final_session_id,
                permission_resolver,
            )
            .await;

        self.dispatch_result(
            visitor_result,
            prompt.prompt,
            span,
            turn_started,
            final_session_id,
            task_id.as_deref(),
        )
        .await
    }
}
