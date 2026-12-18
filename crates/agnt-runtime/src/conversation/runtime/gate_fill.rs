//! The replay boundary's gate fill: the one place a replayed call's card content
//! is derived again, from the call the store kept.

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::conversation::managers::SessionManager;
use agnt_kernel::{PermissionRecord, SessionRecord, ToolCall, ToolRecord};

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
    /// answers over the stored call.
    ///
    /// The store keeps the permission facts and no content — derivation may not
    /// be stored — so a replay derives it again at this one boundary. A tool the
    /// session cannot re-render keeps its facts with no content and logs the
    /// skip: the record still folds, and the fold draws what the drawer can
    /// derive from the call alone.
    pub(super) async fn fill_gate_previews(
        &self,
        records: Vec<SessionRecord>,
    ) -> Vec<SessionRecord> {
        let previews = self.plugin_host.previews();
        let mut filled = Vec::with_capacity(records.len());
        // The call the log opened last: a gate record rides between its call's
        // start and its completion, so the position names the call even for a
        // record that carries only the call's id.
        let mut started: Option<ToolCall> = None;
        for record in records {
            let record = match record {
                SessionRecord::Tool(ToolRecord::Started { call }) => {
                    started = Some(call.clone());
                    SessionRecord::Tool(ToolRecord::Started { call })
                }
                SessionRecord::Permission(permission) => {
                    let call = match &permission {
                        PermissionRecord::Requested { call, .. } => Some(call.clone()),
                        _ => started.clone(),
                    };
                    let content = match &call {
                        Some(call) => previews.replay_content(&call.name.0, &call.arguments).await,
                        None => None,
                    };
                    if content.is_none() {
                        log::debug!(
                            "the replayed call of `{}` carries no card: no render answers it",
                            call.as_ref()
                                .map(|call| call.name.0.as_str())
                                .unwrap_or_default()
                        );
                    }
                    SessionRecord::Permission(permission.with_preview(content))
                }
                other => other,
            };
            filled.push(record);
        }
        filled
    }
}

// endregion: --- Gate fill
