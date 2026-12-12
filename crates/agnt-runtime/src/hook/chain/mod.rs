//! `HookChain<P>` — composable hook implementation built from named concern structs.
//!
//! Each concern (cancellation, sub-turn cap, doom loop, circuit breaker, history
//! snapshot) lives in its own module and has its own unit tests. `HookChain` owns
//! them as named fields and delegates to them in an explicit, readable order inside
//! the `AgentHook` impl.
//!
//! ## Adding a new concern
//!
//! 1. Create `new_concern.rs` + `new_concern_test.rs` under `hook/`.
//! 2. Add a named field on `HookChain`.
//! 3. Call the concern's method inside whichever event method needs it.
//! 4. Nothing else changes.

// region:    --- Modules

mod compaction;
mod dispatch;
mod events;
mod in_place;
mod not_run;
mod outcome;
mod wiring;

pub use compaction::CompactionPath;
pub(crate) use compaction::run_compaction;
pub use in_place::PendingSummary;
pub(crate) use in_place::Supersede;
pub use not_run::{
    CANCELLED_DISPATCH_MESSAGE, CANCELLED_STOP_REASON, NotRunCall, NotRunOutcome, NotRunStart,
    emit_not_run_dispatch,
};

// endregion: --- Modules

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agnt_kernel::bus::CancelRx;

use crate::bus::Bus;
use crate::conversation::compaction::compactor::NuCompactor;
use crate::hook::turn_tools::TurnToolLog;
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::McpToolRegistry;

use super::agent_hook::StopLedger;
use super::anchor_meter::AnchorMeter;
use super::circuit_breaker_guard::CircuitBreakerGuard;
use super::doom_loop::DoomLoopDetector;
use super::history_snapshot::HistorySnapshot;
use super::output_repetition::RepetitionState;
use super::permission_resolver::AsyncPermissionResolver;
use super::subturn_cap::SubTurnCap;
use super::turn_usage::TurnUsage;
use super::unpriced_warnings::UnpricedWarnings;

// region:    --- Types

/// The environment a hook chain publishes into and resolves against.
///
/// Groups the bus and the session working directory so `HookChain::new` stays
/// under clippy's `too_many_arguments` threshold.
#[derive(Clone)]
pub struct HookEnv {
    /// Shared signal bus — tool/LLM/warning events are published here.
    pub bus: Bus,
    /// The session working directory, read to build the argument-sourced
    /// preview for a call the turn stopped before it ran.
    pub cwd: PathBuf,
}

/// Composable hook that delegates to named concern structs in explicit order.
///
/// See module-level docs for the extension pattern.
#[derive(Clone)]
pub struct HookChain<P: AsyncPermissionResolver> {
    cancel_rx: Arc<Mutex<CancelRx>>,
    subturn: SubTurnCap,
    doom: DoomLoopDetector,
    output_repetition: Arc<Mutex<RepetitionState>>,
    /// Enable/disable the repetition guard (doom-loop + output-repetition
    /// detection). When `false`, the detector call sites are skipped.
    repetition_guard: bool,
    /// Whether this turn's reasoning reaches the hook at all: `false` when the
    /// turn selected `Reasoning::Off`, and then no reasoning delta or settle is
    /// published.
    reasoning_enabled: bool,
    circuit: CircuitBreakerGuard,
    history: HistorySnapshot,
    /// Every tool call this turn dispatched and the result each call settled
    /// with. Read after the turn so a stop keeps the in-flight batch that
    /// rig's history drops.
    turn_tools: Arc<TurnToolLog>,
    permission: P,
    /// Shared signal bus — tool/LLM/warning events are published here.
    bus: Bus,
    closure_registry: Arc<ClosureRegistry>,
    mcp_registry: Arc<McpToolRegistry>,
    /// Memory backing the conversation, used to read markers and (optionally) reset
    /// the cache after compaction. Shared with the turn executor via `Arc`.
    memory: crate::conversation::state::memory::MemoryOf,
    /// The session/conversation id this hook compacts.
    conversation_id: String,
    /// Hook-driven compaction machinery: the compactor, carrying rig's
    /// compaction settings and the spec it is fitted to.
    compaction: NuCompactor,
    /// The wire serving this turn's completions. The pricing fallback uses its
    /// spec, so a completion is priced at the rates of the model that served
    /// it — not at the compaction model's.
    model: rig::DynModel<rig::operation::Completion>,
    /// The compaction trigger's meter: the usage the last completion reported,
    /// the request it answered, and the entry it counted through, shared across
    /// turns. `decide_compaction` meters the next request with it; a settled
    /// completion writes what the provider reported.
    meter: AnchorMeter,
    /// The turn's LLM usage, accumulated as each call completes. The turn
    /// executor reads the sums when it publishes the turn-completed event.
    turn_usage: TurnUsage,
    /// The session's cumulative LLM usage. Every call adds into it; it resets
    /// only when the runtime switches sessions.
    session_usage: TurnUsage,
    /// The store-dead latch, shared with the turn's tool infrastructure: the
    /// clean refusal text once the session store could not be opened. While it
    /// is set, the compaction decision opens no store, so an unreadable store
    /// costs one line, not one per turn.
    store_latch: crate::hook::StoreLatch,
    /// Model ids already reported as unpriced, so the warn fires once per
    /// model rather than once per call.
    unpriced_warnings: UnpricedWarnings,
    /// Why this turn's run stopped, recorded when a guard or the user stops it.
    stop: StopLedger,
    /// The summary this turn asked a side-call for, waiting for the between-runs
    /// splice. Shared across the turn's attempts, so the turn asks at most once.
    pending_summary: PendingSummary,
    /// The completion call whose deltas stream now: minted when the call begins,
    /// read by every delta it publishes. Shared with the turn executor, which
    /// owes the tail delta of a call that streamed none.
    inference: crate::hook::CurrentInference,
    /// Where the prompt this run dispatches sits in the history it reports,
    /// stamped when the run starts. Shared with the turn executor, which
    /// anchors a stopped turn's recovery on it.
    prompt: crate::hook::DispatchedPrompt,
    /// When the call now streaming started thinking: stamped by its first
    /// reasoning delta and read by its settle, so the rail reports how long the
    /// model thought.
    reasoning_clock: crate::hook::reasoning_clock::ReasoningClock,
    /// When the call now dispatched started running: stamped by its started
    /// record and read by its settle, so the rail reports how long the call
    /// took.
    tool_clock: crate::hook::tool_clock::ToolClock,
}

// endregion: --- Types

#[cfg(test)]
#[path = "../../../test/hook/chain.rs"]
mod chain_test;
