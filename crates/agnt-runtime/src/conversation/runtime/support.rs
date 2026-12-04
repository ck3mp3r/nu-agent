//! The helpers the runtime's paths share: the system preamble the turn builds,
//! and the compaction-availability fact every session change publishes.

// region:    --- Preamble

use agnt_kernel::bus::FactRecord;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::conversation::compaction::command_availability;
use crate::conversation::managers::SessionManager;

/// Build system preamble from components.
/// Joins non-empty parts with separators. Returns None if all empty.
///
/// The parts are the session's fixed material only. A turn's per-turn context
/// rides the turn's user message, so the bytes this function composes hold from
/// turn to turn and the provider's prefix cache survives.
pub(super) fn build_system_preamble(
    cwd: Option<&str>,
    config_preamble: Option<&str>,
    agent_persona: Option<&str>,
    agents_chain: Option<&str>,
    available_skills: Option<&str>,
) -> Option<String> {
    log::trace!(
        "build_system_preamble: cwd={}, config_preamble={}, agent_persona={}, agents_chain={}, available_skills={}",
        cwd.is_some(),
        config_preamble.is_some(),
        agent_persona.is_some(),
        agents_chain.is_some(),
        available_skills.is_some()
    );

    let parts: Vec<&str> = [
        cwd,
        config_preamble,
        agent_persona,
        agents_chain,
        available_skills,
    ]
    .into_iter()
    .flatten()
    .collect();

    if parts.is_empty() {
        None
    } else {
        log::debug!(
            "build_system_preamble: parts_count={}, total_len={}",
            parts.len(),
            parts.iter().map(|p| p.len()).sum::<usize>()
        );
        Some(parts.join("\n\n---\n\n"))
    }
}

// endregion: --- Preamble

// region:    --- Compaction availability

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<InnerMemory = crate::session::CachedMemory>,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Publish whether the compaction commands would do their work in the session
    /// now.
    ///
    /// One read, one publication: a surface derives each command's availability
    /// from this fact, and both the sweep and the undo consult the same answer
    /// before they dispatch. Recomputed where the answer changes — a session
    /// switch, the end of a turn, and the end of a rewrite. A runtime with no
    /// session attached publishes nothing.
    ///
    /// `&mut self` because the bus publication is the effect this method exists
    /// for, and the borrow keeps the caller's future `Send` without demanding
    /// `Sync` from every manager a runtime is generic over.
    pub(super) async fn publish_compaction_availability(&mut self) {
        let Some(session_id) = self.final_session_id.as_deref() else {
            return;
        };
        let facts = command_availability(
            self.session.inner_memory(),
            session_id,
            self.compaction.settings(),
        )
        .await;
        let _ = self
            .bus
            .facts()
            .publish(FactRecord::CommandAvailability(facts));
    }
}

// endregion: --- Compaction availability
