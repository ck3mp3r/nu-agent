//! The runtime's tool permission snapshot: the active persona's catalog read
//! fresh as the rows a Tools panel shows.

use agnt_kernel::ToolPermissionRow;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::conversation::managers::SessionManager;
use crate::protocol::ToolPermissionSnapshot;
use crate::protocol::tool_permission_rows;

impl<Prov, Tools, Sess, Persona, Multi> ToolPermissionSnapshot
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager + Send,
    Tools: ToolManager + Send,
    Sess: SessionManager + Send,
    Persona: PersonaManager + Send,
    Multi: MultiAgentManager + Send,
{
    fn tool_permission_snapshot(&self) -> Vec<ToolPermissionRow> {
        tool_permission_rows(
            self.tools.tool_definitions(),
            self.mcp_state.mcp_registry(),
            self.permission_state.permissions(),
        )
    }
}
