//! The session grant cache: the "Allow always" decisions one session holds.

use std::collections::HashMap;

use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::tools::handler::ToolSource;

use super::decision::{PermissionAction, PermissionDecision};

#[derive(Debug, Default, Clone)]
pub struct SessionGrantCache {
    grants_by_scope: HashMap<SessionGrantScopedKey, PermissionAction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SessionGrantScopedKey {
    matched_rule_identity: String,
    tool_name: String,
    source: ToolSource,
    target_field: Option<String>,
}

impl SessionGrantScopedKey {
    /// Deterministic cache key for allow_always session grants.
    ///
    /// Scope fields intentionally include matched rule identity *and* request context (tool name,
    /// source, and target field) to prevent grant leakage across unrelated tools (for example
    /// when broad global ask rules match). Tool-call arguments are not part of the key, so a grant
    /// covers every call that shares the same tool, source, and matched rule identity.
    fn from_request(
        decision: &PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        _args: &JsonMap<String, JsonValue>,
    ) -> Self {
        Self {
            matched_rule_identity: decision.matched_rule.identity.clone(),
            tool_name: tool_name.to_string(),
            source,
            target_field: decision.matched_rule.target_field.clone(),
        }
    }
}

impl SessionGrantCache {
    pub fn get(
        &self,
        decision: &PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        args: &JsonMap<String, JsonValue>,
    ) -> Option<PermissionAction> {
        let key = SessionGrantScopedKey::from_request(decision, tool_name, source, args);
        self.grants_by_scope.get(&key).copied()
    }

    pub fn insert_allow_always(
        &mut self,
        decision: &PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        args: &JsonMap<String, JsonValue>,
    ) {
        let key = SessionGrantScopedKey::from_request(decision, tool_name, source, args);
        self.grants_by_scope.insert(key, PermissionAction::Allow);
    }

    /// The decision this cache's grants imply, or the decision unchanged when it holds none.
    pub(crate) fn override_decision(
        &self,
        decision: PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        args: &JsonMap<String, JsonValue>,
    ) -> PermissionDecision {
        if let Some(action) = self.get(&decision, tool_name, source, args) {
            return PermissionDecision { action, ..decision };
        }
        decision
    }

    /// Clear all session grants. Used when switching agents so that
    /// "Allow always" grants from the previous agent do not persist.
    pub fn clear(&mut self) {
        self.grants_by_scope.clear();
    }

    /// Clear session grants for tools belonging to a specific MCP server.
    /// Used when disabling an MCP server so that its tool grants are revoked.
    /// MCP tool names use the format `{server_name}__{tool_name}`.
    pub fn clear_server(&mut self, server_name: &str) {
        let prefix = format!("{server_name}__");
        self.grants_by_scope
            .retain(|key, _| !key.tool_name.starts_with(&prefix));
    }
}
