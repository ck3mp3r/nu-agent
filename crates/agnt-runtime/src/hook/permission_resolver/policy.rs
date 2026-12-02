//! The policy resolver: TTY mode, no card, no prompt.

use std::sync::{Arc, Mutex as StdMutex};

use serde_json::Value as JsonValue;

use crate::bus::{CancelTx, DispositionsTx, FactsTx, PermissionCard};
use crate::tools::authz::{
    AskApprovalHook, AskChoice, AskContext, PermissionsConfig, SessionGrantCache,
};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::{
    AuthorizationFlowContext, McpToolRegistry, ToolSource, enforce_authorization_for_tool_call,
};
use crate::types::{CallId, ToolCall, ToolFunction, ToolName};
use agnt_kernel::ToolCallId as KernelCallId;

use super::{
    AsyncPermissionResolver, PermissionDecision, publish_auto_resolved, resolve_tool_source,
};

// ---------------------------------------------------------------------------
// NoOp helpers for policy-only path
// ---------------------------------------------------------------------------

/// An ask hook that always denies without user interaction.
/// Used by [`PolicyPermissionResolver`] to make the "Ask" case return Deny.
struct NoOpAskHook;

impl AskApprovalHook for NoOpAskHook {
    async fn choose(
        &mut self,
        _decision: &crate::tools::authz::PermissionDecision,
        _tool_name: &str,
        _source: ToolSource,
        _args: &JsonValue,
        _ask_context: &AskContext,
    ) -> AskChoice {
        AskChoice::Deny
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
// PolicyPermissionResolver (TTY mode)
// ---------------------------------------------------------------------------

/// Policy-only permission resolver for non-interactive (TTY) mode.
///
/// Evaluates static permission rules and returns immediately.
/// If the policy says "Ask", the [`NoOpAskHook`] converts it to `Deny`.
#[derive(Clone)]
pub struct PolicyPermissionResolver {
    pub permissions: Arc<PermissionsConfig>,
    pub session_grants: Arc<StdMutex<SessionGrantCache>>,
    pub closure_registry: Arc<ClosureRegistry>,
    pub mcp_registry: Arc<McpToolRegistry>,
}

impl AsyncPermissionResolver for PolicyPermissionResolver {
    fn resolve(
        &self,
        tool_name: &str,
        arguments: &str,
        tool_call_id: Option<String>,
        dispositions: &DispositionsTx,
        facts: &FactsTx,
        _cancel: &CancelTx,
    ) -> impl std::future::Future<Output = PermissionDecision> + Send {
        let tool_name = tool_name.to_string();
        let arguments = arguments.to_string();
        let permissions = Arc::clone(&self.permissions);
        let session_grants = Arc::clone(&self.session_grants);
        let closure_registry = Arc::clone(&self.closure_registry);
        let mcp_registry = Arc::clone(&self.mcp_registry);
        // No card is drawn in this mode, so the policy path never reads the
        // cancel concern: only the interactive resolver awaits an answer.
        let dispositions = dispositions.clone();
        let facts = facts.clone();

        async move {
            let args_json: JsonValue = serde_json::from_str(&arguments)
                .unwrap_or(JsonValue::Object(serde_json::Map::new()));
            let call_id = tool_call_id.unwrap_or_else(|| "synthetic".to_string());
            let source = resolve_tool_source(&tool_name, &closure_registry, &mcp_registry);
            let Ok(tool_name_typed) = ToolName::new(tool_name.clone()) else {
                return PermissionDecision::Deny {
                    reason: "Permission denied: empty tool name".to_string(),
                };
            };
            let tool_call = ToolCall::new(
                CallId::from_wire(call_id),
                ToolFunction::new(tool_name_typed, args_json),
            );
            let flow_context = AuthorizationFlowContext {
                ask_context: AskContext::default(),
            };

            let outcome = enforce_authorization_for_tool_call(
                &tool_call,
                source,
                &permissions,
                session_grants,
                &flow_context,
                &mut NoOpAskHook,
            )
            .await;

            // The policy resolved without a card: no surface draws one, so the
            // record carries no preview and names the call it resolved.
            publish_auto_resolved(
                &dispositions,
                &facts,
                &outcome,
                PermissionCard::default(),
                KernelCallId::new(&tool_name, &arguments),
            );

            match outcome.deny_reason {
                Some(reason) => PermissionDecision::Deny { reason },
                None => PermissionDecision::Allow,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// InteractivePermissionResolver (TUI mode)
// ---------------------------------------------------------------------------
