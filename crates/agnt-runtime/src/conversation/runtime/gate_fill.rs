//! The replay boundary's gate fill: the one place a replayed call's card content
//! is derived again, from the arguments the store kept.

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::conversation::managers::SessionManager;
use crate::protocol::contracts::UiMessageSnapshot;

// region:    --- Gate fill

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Fill every replayed call's gate card with the content its own render
    /// answers over the stored arguments.
    ///
    /// The store keeps the permission facts and no content — derivation may not
    /// be stored — so a replay derives it again at this one boundary. A tool the
    /// session cannot re-render keeps its facts with no content and logs the
    /// skip: the record still projects, and the fold draws what the drawer can
    /// derive from the call alone.
    pub(super) async fn fill_gate_previews(
        &self,
        snapshots: Vec<UiMessageSnapshot>,
    ) -> Vec<UiMessageSnapshot> {
        let previews = self.plugin_host.previews();
        let mut filled = Vec::with_capacity(snapshots.len());
        for mut snapshot in snapshots {
            let Some(gate) = snapshot.gate.clone() else {
                filled.push(snapshot);
                continue;
            };
            let content = match (snapshot.tool_name(), snapshot.tool_arguments()) {
                (Some(tool), Some(arguments)) => previews.replay_content(tool, arguments).await,
                _ => None,
            };
            if content.is_none() {
                log::debug!(
                    "the replayed call of `{}` carries no card: no render answers it",
                    snapshot.tool_name().unwrap_or_default()
                );
            }
            snapshot.gate = Some(gate.with_preview(content));
            filled.push(snapshot);
        }
        filled
    }
}

// endregion: --- Gate fill
