//! Conversation turn context types: `TurnConversation`, `TurnInput`, `TurnContext`.

use std::time::Duration;

use agnt_kernel::A2aTaskRecord;

use crate::config::Config;
use crate::conversation::compaction::compactor::NuCompactor;
use crate::conversation::state::memory::MemoryOf;

use super::execute::CANCEL_GRACE;
use super::executor::ToolInfra;
use super::store::TurnMemory;

/// Context for executing a conversation turn.
pub struct TurnConversation<M: TurnMemory = MemoryOf> {
    /// The session's memory, opened for the turn's store and fact tables.
    pub memory: M,
    pub conversation_id: String,
    /// The persona that answered the turn, empty when none was loaded.
    ///
    /// The settled turn records it as its agent.
    pub agent: String,
    /// Whether this turn belongs to a persistent session.
    ///
    /// When `false` (transient), the turn's message delta is not persisted: no
    /// session log is written for a stateless one-shot invocation. When `true`,
    /// the agent writes the run's delta to the session's rig-memory store.
    pub has_session: bool,
    /// The model this turn's agent is built from. The runtime hands the turn
    /// the model its slot holds, so a switch landing after this turn cannot
    /// change the model the turn already read.
    pub dyn_model: std::sync::Arc<std::sync::Mutex<rig::DynModel<rig::operation::Completion>>>,
    /// Hook-driven compaction machinery: the compactor with rig's compaction
    /// settings and the spec its summaries are fitted to.
    pub compaction: NuCompactor,
}

impl<M: TurnMemory> TurnConversation<M> {
    /// The shared model slot, recovered if a switch panicked mid-swap.
    pub(crate) fn lock_dyn_model(
        &self,
    ) -> std::sync::MutexGuard<'_, rig::DynModel<rig::operation::Completion>> {
        self.dyn_model
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub struct TurnInput<'a> {
    pub prompt: String,
    pub preamble: Option<&'a str>,
    /// The text the session's prompt filters composed for this turn, `None`
    /// when no filter answered.
    ///
    /// It becomes the leading text part of the turn's user message, ahead of
    /// the prompt part: the material rides the turn, never the system block.
    pub augmentation: Option<&'a str>,
    /// The turn's per-turn context: the model-facing data the dispatch handed
    /// this turn, `None` for every prompt that carries none.
    ///
    /// It becomes the last text part of the turn's user message, after the
    /// prompt part: the material rides the turn, never the system block, so the
    /// system block's bytes hold from turn to turn.
    pub context: Option<&'a str>,
    pub max_turns: Option<u32>,
}

pub struct TurnContext<'a, M: TurnMemory = MemoryOf> {
    pub(crate) conversation: TurnConversation<M>,
    pub(crate) input: TurnInput<'a>,
    pub(crate) tool_infra: ToolInfra,
    pub(crate) config: &'a Config,
    /// How long the turn keeps draining the stream after a bus cancel signal.
    /// Defaults to [`CANCEL_GRACE`]; tests set a short bound.
    pub(crate) cancel_grace: Duration,
    /// The A2A completion record the turn's dispatch carried, when it carried
    /// one: the peer task the row derives from, typed.
    ///
    /// The payload the dispatcher handed the turn is parsed once at the runtime
    /// boundary and rides here as data, so the settle records the record itself
    /// and no stage parses rendered text to find it. A turn dispatched from a
    /// surface submit or an inbound prompt carries `None`.
    pub(crate) a2a_task: Option<A2aTaskRecord>,
}

impl<'a, M: TurnMemory> TurnContext<'a, M> {
    pub fn new(
        conversation: TurnConversation<M>,
        input: TurnInput<'a>,
        tool_infra: ToolInfra,
        config: &'a Config,
    ) -> Self {
        Self {
            conversation,
            input,
            tool_infra,
            config,
            cancel_grace: CANCEL_GRACE,
            a2a_task: None,
        }
    }

    /// Set how long the turn keeps draining the stream after a bus cancel
    /// signal. Tests pass a short bound so a stalled stream returns quickly.
    pub fn with_cancel_grace(mut self, cancel_grace: Duration) -> Self {
        self.cancel_grace = cancel_grace;
        self
    }

    /// Carry the completion record the turn's dispatch handed it.
    ///
    /// The settle writes it as the turn's `a2a_tasks` fact, so a reloaded
    /// session joins the turn to the record instead of replaying stored text.
    pub(crate) fn with_a2a_task(mut self, a2a_task: Option<A2aTaskRecord>) -> Self {
        self.a2a_task = a2a_task;
        self
    }
}
