//! The builder's budget handle accessor: the live handle every registered tool
//! reads, handed to the runtime.

use super::AgentRuntimeBuilder;
use crate::tools::handler::builtin_tool::ToolBudget;

impl AgentRuntimeBuilder {
    /// A clone of the budget handle every registered tool reads: the composition
    /// root hands it to the runtime, which writes the persona's caps into it.
    pub fn tool_budget(&self) -> ToolBudget {
        self.budget.clone()
    }
}
