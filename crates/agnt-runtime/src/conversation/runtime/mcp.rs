//! The runtime's MCP surface: the enable switch and the tool counts a surface
//! reports.

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use super::publish_tool_permissions;
use crate::bus::FactRecord;
use crate::conversation::managers::SessionManager;
use crate::protocol::McpManagement;
use crate::protocol::contracts::McpUsabilityState;
use crate::tools::mcp::runtime::McpRuntime;

impl<Prov, Tools, Sess, Persona, Multi> McpManagement
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send,
    Tools: ToolManager + Send,
    Sess: SessionManager + Send,
    Persona: PersonaManager + Send,
    Multi: MultiAgentManager + Send,
{
    async fn set_mcp_server_enabled(
        &mut self,
        name: &str,
        enabled: bool,
    ) -> Result<McpUsabilityState, String> {
        if !enabled {
            self.permission_state.clear_session_grants_for_server(name);
        }
        let handle = self.tool_server_handle.clone();
        let state = self
            .mcp_state
            .set_mcp_server_enabled(&handle, name, enabled, self.tools.tool_definitions_mut())
            .await?;
        // The toggle changed which tools the registry serves, so a Tools panel
        // that is already open redraws from the new rows.
        publish_tool_permissions(self, self.bus.facts());
        Ok(state)
    }

    fn attach_mcp_connect_batch(&mut self, batch: McpRuntime) -> Result<(), String> {
        let attached: Vec<String> = batch.connected_servers().map(str::to_string).collect();
        let failures: Vec<(String, String)> = batch
            .failures()
            .iter()
            .map(|(server, reason)| (server.clone(), reason.clone()))
            .collect();

        self.mcp_state
            .attach_mcp_connect_batch(batch, self.tools.tool_definitions_mut())?;

        let facts = self.bus.facts();
        let _ = facts.publish(FactRecord::McpVisibleToolTotal(
            self.llm_visible_mcp_tool_count(),
        ));
        for (server, names) in self.llm_visible_mcp_tool_names_by_server() {
            let _ = facts.publish(FactRecord::McpVisibleToolCount {
                server: server.clone(),
                count: names.len(),
            });
            let _ = facts.publish(FactRecord::McpVisibleToolNames { server, names });
        }
        for server in attached {
            let _ = facts.publish(FactRecord::McpServerState {
                server,
                state: McpUsabilityState::Enabled.into(),
                error: None,
            });
        }
        for (server, reason) in failures {
            let _ = facts.publish(FactRecord::McpServerState {
                server,
                state: McpUsabilityState::Failed.into(),
                error: Some(reason),
            });
        }

        Ok(())
    }

    fn mcp_failure_reason(&self, server_name: &str) -> Option<String> {
        self.mcp_state
            .mcp_failure_reason(server_name)
            .map(str::to_string)
    }

    fn llm_visible_mcp_tool_count(&self) -> usize {
        self.mcp_state
            .llm_visible_mcp_tool_count(&self.tools.active_definitions(
                self.mcp_state.mcp_registry(),
                self.permission_state.permissions(),
            ))
    }

    fn llm_visible_mcp_tool_count_for_server(&self, server_name: &str) -> usize {
        self.mcp_state.llm_visible_mcp_tool_count_for_server(
            server_name,
            &self.tools.active_definitions(
                self.mcp_state.mcp_registry(),
                self.permission_state.permissions(),
            ),
        )
    }

    fn llm_visible_mcp_tool_names_by_server(&self) -> Vec<(String, Vec<String>)> {
        self.mcp_state
            .llm_visible_mcp_tool_names_by_server(&self.tools.active_definitions(
                self.mcp_state.mcp_registry(),
                self.permission_state.permissions(),
            ))
    }
}
