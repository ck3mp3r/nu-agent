//! AgentHook — transition shim.
//!
//! All implementation lives in the concern modules and `chain.rs`.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use agnt_kernel::bus::Stream;
use agnt_kernel::{InferenceRecord, SessionRecord, StopCause};

use crate::conversation::compaction::compactor::NuCompactor;
use crate::conversation::state::memory::MemoryOf;
use crate::hook::anchor_meter::AnchorMeter;
use crate::tools::mcp::circuit_breaker::McpCircuitBreaker;

pub use crate::hook::chain::HookChain;
pub use crate::hook::doom_loop::{DOOM_LOOP_THRESHOLD, DoomLoopState};
pub use crate::hook::output_repetition::RepetitionState;
pub use crate::hook::permission_resolver::{AsyncPermissionResolver, PermissionDecision};
pub use crate::hook::turn_usage::TurnUsage;

/// The last clean store refusal, shared by the hook chain and the turn's
/// tool infrastructure: `None` while the session store opens, and the refusal
/// text once it could not, so no further per-turn attempt is made.
#[derive(Clone, Default)]
pub struct StoreLatch {
    refusal: Arc<Mutex<Option<String>>>,
}

impl StoreLatch {
    /// The latched refusal, `None` while the store opens.
    pub(crate) fn refusal(&self) -> Option<String> {
        self.lock_refusal().clone()
    }

    /// Latch a refusal, answering whether this call took the latch.
    ///
    /// A second refusal finds the latch set and answers `false`, so the caller
    /// emits its one clean line only once.
    pub(crate) fn latch(&self, refusal: impl Into<String>) -> bool {
        let mut slot = self.lock_refusal();
        if slot.is_some() {
            return false;
        }
        *slot = Some(refusal.into());
        true
    }

    /// Clear the latch: a store that opened, or a switch to another session.
    ///
    /// A refusal belongs to one conversation, so it never survives a switch.
    pub(crate) fn clear(&self) {
        *self.lock_refusal() = None;
    }

    /// The refusal cell, recovered if a writer panicked mid-update.
    fn lock_refusal(&self) -> MutexGuard<'_, Option<String>> {
        self.refusal.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Why the turn's run stopped, recorded by the hook that decided to stop.
///
/// A hook stop carries its reason text through rig, and text is content: the
/// cause travels beside it as data, recorded here by the producer that acted on
/// it. The turn executor reads it to narrate the stop and to decide whether a
/// repetition stop becomes a steering retry — neither consumer parses the text.
#[derive(Clone, Default)]
pub struct StopLedger {
    cause: Arc<Mutex<Option<StopCause>>>,
}

impl StopLedger {
    /// Record the cause. The first stop of a turn wins: a stopped stream ends
    /// the run, so a later record would describe work that never happened.
    pub fn record(&self, cause: StopCause) {
        let mut slot = self.lock_cause();
        if slot.is_none() {
            *slot = Some(cause);
        }
    }

    /// Take the recorded cause, leaving the ledger empty.
    pub fn take(&self) -> Option<StopCause> {
        self.lock_cause().take()
    }

    /// The cause cell, recovered if a recorder panicked mid-update.
    fn lock_cause(&self) -> MutexGuard<'_, Option<StopCause>> {
        self.cause.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Record the stop and narrate it on the record stream.
    ///
    /// One place, so a stop's cause and its record can never disagree. A failed
    /// publish means no subscriber is attached (zero retention), not an error.
    pub fn narrate(&self, stream: &Stream, cause: StopCause, reason: &str) {
        self.record(cause);
        let _ = stream.publish(SessionRecord::Inference(InferenceRecord::Stopped {
            cause,
            reason: reason.to_string(),
        }));
    }
}

/// Session-scoped state shared across turns via the hook.
///
/// Bundles the `Arc<Mutex<…>>` state that outlives individual turns and
/// must accumulate across them (circuit breaker failures, doom loop
/// signatures), plus the memory backend, compactor, compaction policy, and
/// force-compact flag used by the hook's compaction logic.
#[derive(Clone)]
pub struct HookState {
    pub circuit_breaker: Arc<Mutex<McpCircuitBreaker>>,
    pub doom_state: Arc<Mutex<DoomLoopState>>,
    /// Session-scoped assistant-output repetition state, shared across turns
    /// via the hook. Survives caller retries so consecutive text-only
    /// completions accumulate across executor attempts.
    pub output_repetition: Arc<Mutex<RepetitionState>>,
    /// Enable/disable the repetition guard (doom-loop + output-repetition
    /// detection). When `false`, the hook chain skips all detector calls.
    pub repetition_guard: bool,
    /// Whether this turn's reasoning reaches the hook at all. `false` when the
    /// turn's config selects `Reasoning::Off`: the chain then drops every
    /// reasoning delta and publishes no reasoning record, so a surface shows
    /// nothing rather than an empty rail.
    pub reasoning_enabled: bool,
    /// Memory backing the conversation (shared with the turn executor).
    pub memory: MemoryOf,
    /// The session/conversation id this hook compacts.
    pub conversation_id: String,
    /// Hook-driven compaction machinery: the compactor with rig's compaction
    /// settings and the spec its summaries are fitted to.
    pub compaction: NuCompactor,
    /// The wire serving this turn's completions. The pricing fallback uses its
    /// spec, so a completion is priced at the rates of the model that served
    /// it — not at the compaction model's.
    pub model: rig::DynModel<rig::operation::Completion>,
    /// The compaction trigger's meter: the usage the last completion reported,
    /// the request it answered, and the entry it counted through. Shared across
    /// turns, so the decision meters the next request with what the last one
    /// actually cost.
    pub meter: AnchorMeter,
    /// The turn's LLM usage, accumulated as each call completes. Created per
    /// turn, so the sums never carry over into the next one; the turn executor
    /// reads them when it publishes the turn-completed event.
    pub turn_usage: TurnUsage,
    /// The session's cumulative LLM usage. Shared across turns; the chain adds
    /// every call into it, and it resets only when the runtime switches
    /// sessions.
    pub session_usage: TurnUsage,
    /// The store-dead latch: the clean refusal text once the session store
    /// could not be opened, `None` while it opens. Shared with the turn's
    /// `ToolInfra` so a session change can clear it.
    pub store_latch: StoreLatch,
    /// The summary this turn asked a side-call for, waiting for the between-runs
    /// splice. Created per turn with the turn's tool infrastructure, so the
    /// executor can read it after the run.
    pub pending_summary: crate::hook::chain::PendingSummary,
}

#[cfg(test)]
#[path = "../../test/hook/agent_hook.rs"]
mod agent_hook_test;
