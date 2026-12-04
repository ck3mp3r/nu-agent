//! The interactive resolver: TUI mode, one card per prompted call.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use serde_json::Value as JsonValue;

use agnt_kernel::bus::{CancelEvent, OneshotTx};
use agnt_kernel::{
    BuiltinKind, PermissionRecord, RequestId, ToolCall as KernelToolCall,
    ToolCallId as KernelCallId,
};

use crate::bus::{
    CancelTx, DispositionsTx, FactsTx, PermissionCard, request_permission, settle_permission,
};
use crate::hook::turn_tools::TurnToolLog;
use crate::plugin::PluginPreviews;
use crate::protocol::event::{
    PermissionDecision as ProtocolPermissionDecision, PermissionRequestContext,
};
use crate::tools::authz::{
    AskApprovalHook, AskChoice, AskContext, PermissionsConfig, SessionGrantCache, apply_ask_choice,
};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::{
    AuthorizationFlowContext, McpToolRegistry, ToolSource, enforce_authorization_for_tool_call,
    pre_authorize_fs_tool,
};
use crate::types::{CallId, ToolCall, ToolFunction, ToolName};

use super::gate::{GateOutcome, OpenGate, await_gate_decision};
use super::{
    AsyncPermissionResolver, DECISION_TIMED_OUT_DENY_REASON, PermissionDecision,
    TURN_CANCELLED_DENY_REASON, lock_pending, lock_session_grants, publish_auto_resolved,
    resolve_tool_source, stamp_gate, summarize_ask_payload,
};

/// Capturing hook for the interactive resolver: records whether Ask was
/// triggered and saves the context needed to build `PermissionRequestContext`.
struct AskContextCapture {
    /// Whether `choose` was called (i.e. the policy said Ask).
    pub was_called: bool,
    /// The permission request context captured from the hook arguments.
    pub captured_context: Option<PermissionRequestContext>,
    /// The authz decision captured from the sentinel run (used to write the cache key).
    pub captured_auth_decision: Option<crate::tools::authz::PermissionDecision>,
    /// Raw JSON arguments string of the tool call, as passed to `resolve()`.
    /// The hook only receives the parsed `JsonValue`, so the exact key the TUI
    /// uses for the pending call must be carried in from the caller.
    pub raw_arguments: String,
}

impl AskApprovalHook for AskContextCapture {
    async fn choose(
        &mut self,
        decision: &crate::tools::authz::PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        args: &JsonValue,
        _ask_context: &AskContext,
    ) -> AskChoice {
        self.was_called = true;
        let call = KernelToolCall::new(tool_name, source, self.raw_arguments.clone());
        self.captured_context = Some(PermissionRequestContext {
            call,
            mode: args
                .get("mode")
                .and_then(JsonValue::as_str)
                .map(ToString::to_string),
            matched_rule_identity: decision.matched_rule.identity.clone(),
            scope: decision.matched_rule.scope.to_string(),
            target_field: decision.matched_rule.target_field.clone(),
            pattern: decision.matched_rule.pattern.clone(),
            summary: summarize_ask_payload(args),
        });
        self.captured_auth_decision = Some(decision.clone());
        // AskContextCapture only captures context for the TUI oneshot flow.
        // The actual gate record is published on the dispositions lane in resolve().
        AskChoice::Deny
    }
}

/// Interactive permission resolver for TUI mode.
///
/// When the policy requires user confirmation ("Ask"), publishes the gate
/// record on the bus and awaits the user's decision. The orchestrator's
/// `PermissionStage` and the ACP permission bridge unblock the waiting
/// `resolve()` future by removing the request's oneshot sender from the shared
/// pending map and sending the decision on it.
///
/// **Design note (deadlock prevention):** This struct does NOT own a `Bus`. It
/// publishes on the bus handed to [`AsyncPermissionResolver::resolve`]
/// directly, so the executor's stack frame (which holds the resolver across the
/// retry loop) never keeps a sender alive that would prevent the drain loop's
/// channel from closing.
#[derive(Clone)]
pub struct InteractivePermissionResolver {
    pub pending: Arc<StdMutex<HashMap<String, OneshotTx<ProtocolPermissionDecision>>>>,
    pub permissions: Arc<PermissionsConfig>,
    pub session_grants: Arc<StdMutex<SessionGrantCache>>,
    pub closure_registry: Arc<ClosureRegistry>,
    pub mcp_registry: Arc<McpToolRegistry>,
    /// Working directory used to resolve relative paths when building the
    /// pre-authorize preview. Must match the cwd the tool handlers use —
    /// `std::env::current_dir()` is the plugin process cwd, which is frozen at
    /// plugin spawn and diverges from the Nushell session cwd after a `cd`.
    cwd: std::path::PathBuf,
    /// The pre-gate card producers the session's plugins declare, keyed by tool
    /// name. Empty for a session that loaded no plugin, and for a plugin tool whose
    /// manifest names no `preview`: such a call has no card, exactly as before.
    previews: PluginPreviews,
    /// The turn's tool log, when the chain wired one: the narration this
    /// resolver publishes is carried onto the call's record here, so the
    /// settle writes the facts the call actually narrated.
    turn_tools: Option<Arc<TurnToolLog>>,
}

impl InteractivePermissionResolver {
    /// Construct a new `InteractivePermissionResolver`.
    ///
    /// # Parameters
    ///
    /// - `pending`: shared map of request-id → oneshot sender, also held by the
    ///   orchestrator's `PermissionStage` and the ACP permission bridge, which
    ///   remove the sender and send the decision to unblock `resolve()`.
    /// - `permissions`: the static permission configuration.
    /// - `session_grants`: shared session grant cache for AllowAlways persistence.
    /// - `closure_registry`: registry of closure-based tools.
    /// - `mcp_registry`: registry of MCP tools.
    /// - `cwd`: the working directory used to resolve relative paths when
    ///   building the pre-authorize preview. Pass the same cwd the tool
    ///   handlers use (the runtime's engine cwd).
    pub fn new(
        pending: Arc<StdMutex<HashMap<String, OneshotTx<ProtocolPermissionDecision>>>>,
        permissions: Arc<PermissionsConfig>,
        session_grants: Arc<StdMutex<SessionGrantCache>>,
        closure_registry: Arc<ClosureRegistry>,
        mcp_registry: Arc<McpToolRegistry>,
        cwd: std::path::PathBuf,
    ) -> Self {
        Self {
            pending,
            permissions,
            session_grants,
            closure_registry,
            mcp_registry,
            cwd,
            previews: PluginPreviews::default(),
            turn_tools: None,
        }
    }

    /// Take the pre-gate card producers `previews` names, so a plugin tool whose
    /// manifest declares a `preview` is asked for its card before the gate.
    ///
    /// A resolver built without this asks no plugin: a session whose plugins
    /// declare no preview, and every test that gates a builtin, keeps the card its
    /// own producer computes.
    pub(crate) fn with_plugin_previews(mut self, previews: PluginPreviews) -> Self {
        self.previews = previews;
        self
    }
}

impl AsyncPermissionResolver for InteractivePermissionResolver {
    fn set_turn_log(&mut self, turn_log: Arc<TurnToolLog>) {
        self.turn_tools = Some(turn_log);
    }

    fn resolve(
        &self,
        tool_name: &str,
        arguments: &str,
        tool_call_id: Option<String>,
        dispositions: &DispositionsTx,
        facts: &FactsTx,
        cancel: &CancelTx,
    ) -> impl std::future::Future<Output = PermissionDecision> + Send {
        let tool_name = tool_name.to_string();
        let arguments = arguments.to_string();
        let permissions = Arc::clone(&self.permissions);
        let session_grants = Arc::clone(&self.session_grants);
        let closure_registry = Arc::clone(&self.closure_registry);
        let mcp_registry = Arc::clone(&self.mcp_registry);
        let pending = Arc::clone(&self.pending);
        let dispositions = dispositions.clone();
        let facts = facts.clone();
        let cancel = cancel.clone();
        let cwd = self.cwd.clone();
        let previews = self.previews.clone();
        let turn_tools = self.turn_tools.clone();

        async move {
            let args_json: JsonValue = serde_json::from_str(&arguments)
                .unwrap_or(JsonValue::Object(serde_json::Map::new()));
            let call_id = tool_call_id.unwrap_or_else(|| "synthetic".to_string());
            let call_key = CallId::from_wire(call_id);
            let source = resolve_tool_source(&tool_name, &closure_registry, &mcp_registry);
            // Build the pre-authorize preview (e.g. an edit diff) so the Ask
            // prompt below can show it before the user decides. The cwd is the
            // runtime's engine cwd — the same one the tool handlers use — so
            // relative paths resolve identically here and at execution time.
            let builtin_context = tool_name
                .parse::<BuiltinKind>()
                .ok()
                .and_then(|kind| {
                    args_json
                        .as_object()
                        .and_then(|args| pre_authorize_fs_tool(Some(kind), args, &cwd))
                })
                .map(|output| output.ask_context);
            // A plugin tool's card is its own `preview` command, called here with
            // the arguments the model passed: the plugin renders, the gate only
            // carries the answer. A tool whose manifest names none, and a preview
            // that fails or times out, answers no card and the gate runs on.
            let ask_context = match builtin_context {
                Some(ask_context) => ask_context,
                None => previews
                    .ask_context(&tool_name, &args_json)
                    .await
                    .unwrap_or_default(),
            };
            let Ok(tool_name_typed) = ToolName::new(tool_name.clone()) else {
                return PermissionDecision::Deny {
                    reason: "Permission denied: empty tool name".to_string(),
                };
            };
            let tool_call = ToolCall::new(
                call_key.clone(),
                ToolFunction::new(tool_name_typed, args_json),
            );
            let flow_context = AuthorizationFlowContext { ask_context };

            let mut capture_hook = AskContextCapture {
                was_called: false,
                captured_context: None,
                captured_auth_decision: None,
                raw_arguments: arguments.clone(),
            };

            let outcome = {
                enforce_authorization_for_tool_call(
                    &tool_call,
                    source,
                    &permissions,
                    Arc::clone(&session_grants),
                    &flow_context,
                    &mut capture_hook,
                )
                .await
            };

            if !capture_hook.was_called {
                // Policy had an explicit Allow or Deny — no user interaction
                // needed. The record carries the card content the producer
                // computed, so the drawer joins it to the call by id.
                let card = PermissionCard {
                    shows_preview: flow_context.ask_context.shows_preview,
                    content: flow_context.ask_context.preview.clone(),
                };
                let record = publish_auto_resolved(
                    &dispositions,
                    &facts,
                    &outcome,
                    card,
                    KernelCallId::new(&tool_name, &arguments),
                );
                stamp_gate(&turn_tools, &call_key, record);
                match outcome.deny_reason {
                    Some(reason) => PermissionDecision::Deny { reason },
                    None => PermissionDecision::Allow,
                }
            } else {
                // Policy said Ask — publish the gate on the bus and await the
                // user's decision. The request's identity is the call itself.
                let context =
                    capture_hook
                        .captured_context
                        .unwrap_or_else(|| PermissionRequestContext {
                            call: KernelToolCall::new(
                                tool_name.as_str(),
                                ToolSource::Unknown,
                                &arguments,
                            ),
                            mode: None,
                            matched_rule_identity: "unknown".to_string(),
                            scope: "unknown".to_string(),
                            target_field: None,
                            pattern: "*".to_string(),
                            summary: String::new(),
                        });
                let card = PermissionCard {
                    shows_preview: flow_context.ask_context.shows_preview,
                    content: flow_context.ask_context.preview.clone(),
                };

                let (tx, rx) = OneshotTx::<ProtocolPermissionDecision>::channel("permission");
                // Subscribe before publishing the request: a cancel sent in
                // response to the card must be observed, and a broadcast
                // subscriber only sees events sent after it subscribes. Two
                // subscribers — the gate's own task and this caller — are
                // taken here for that reason: a task that subscribed after
                // the publish could miss the stop the card provoked.
                let mut cancel_rx = cancel.subscribe();
                let gate_cancel_rx = cancel.subscribe();
                let request_id = match request_permission(&dispositions, &facts, context, card) {
                    Ok((request_id, record)) => {
                        stamp_gate(&turn_tools, &call_key, record);
                        request_id
                    }
                    // The lane was closed, so no record reached it: the gate
                    // still needs an id to await, and nothing to carry.
                    Err(_) => RequestId::mint(),
                };
                lock_pending(&pending).insert(request_id.as_str().to_string(), tx);

                // The rule the card showed, read once here: the funnel and the
                // gate's settle both record it, and the gate's task cannot
                // reach the capture hook.
                let matched_rule_identity = capture_hook
                    .captured_auth_decision
                    .as_ref()
                    .map(|decision| decision.matched_rule.identity.clone())
                    .unwrap_or_default();

                // The wait runs in its own task. This caller's future is part
                // of the tool call's tree, which the wrapper's cancel race may
                // drop mid-poll; a drop must not take the gate's settle with
                // it, so the settle waits where no race can reach it.
                let timeout_deadline = permissions
                    .decision_timeout()
                    .map(|timeout| tokio::time::Instant::now() + timeout);
                let (outcome_tx, mut outcome_rx) =
                    OneshotTx::<GateOutcome>::channel("gate-outcome");
                tokio::spawn(await_gate_decision(
                    rx,
                    gate_cancel_rx,
                    timeout_deadline,
                    OpenGate {
                        pending: Arc::clone(&pending),
                        dispositions: dispositions.clone(),
                        facts: facts.clone(),
                        request_id: request_id.clone(),
                        rule_identity: matched_rule_identity.clone(),
                    },
                    outcome_tx,
                ));

                // The caller still stops waiting the moment the turn is
                // cancelled: the gate's task owns the cancelled settle, this
                // arm only ends the wait.
                let gate_outcome = loop {
                    tokio::select! {
                        outcome = &mut outcome_rx => {
                            break outcome.unwrap_or(GateOutcome::Cancelled);
                        }
                        event = cancel_rx.recv() => {
                            if matches!(event, Ok(CancelEvent::Requested)) {
                                return PermissionDecision::Deny {
                                    reason: TURN_CANCELLED_DENY_REASON.to_string(),
                                };
                            }
                        }
                    }
                };
                let protocol_decision = match gate_outcome {
                    GateOutcome::Decided(decision) => decision,
                    // The gate's task settled these; the caller only reports
                    // why it stopped waiting.
                    GateOutcome::Cancelled => {
                        return PermissionDecision::Deny {
                            reason: TURN_CANCELLED_DENY_REASON.to_string(),
                        };
                    }
                    GateOutcome::TimedOut => {
                        return PermissionDecision::Deny {
                            reason: DECISION_TIMED_OUT_DENY_REASON.to_string(),
                        };
                    }
                };

                // The decision funnel: every prompted decision passes through
                // here, so one publish covers the TUI and ACP modes. The cancel
                // and timeout branches above return before this point, so they
                // publish no submitted event — no decision was submitted.
                //
                // The payload carries no origin. A TUI answer, an ACP client
                // answer, an ACP reject-always memory deny, and the ACP
                // drain-end forced deny all arrive here as a submitted
                // decision. A gate whose decision channel closed breaks the
                // wait above with `Deny`, which is the accurate answer at this
                // level.
                settle_permission(
                    &dispositions,
                    &facts,
                    PermissionRecord::Decided {
                        request_id: request_id.clone(),
                        decision: protocol_decision,
                        rule_identity: matched_rule_identity,
                    },
                );

                let ask_choice = match protocol_decision {
                    ProtocolPermissionDecision::AllowOnce => AskChoice::AllowOnce,
                    ProtocolPermissionDecision::AllowAlways => AskChoice::AllowAlways,
                    ProtocolPermissionDecision::Deny => AskChoice::Deny,
                };

                // Use the authz::PermissionDecision captured during the sentinel run.
                // This is the same decision the user was shown — no second evaluation needed.
                if let Some(auth_decision) = capture_hook.captured_auth_decision {
                    let mut grants = lock_session_grants(&session_grants);
                    apply_ask_choice(
                        auth_decision,
                        ask_choice,
                        &mut grants,
                        &tool_name,
                        source,
                        &tool_call.function.arguments,
                    );
                }

                match ask_choice {
                    // The sentinel run's capture hook always answers Deny, so the
                    // authz gate already built the reason from the rule that
                    // triggered the permission prompt — reuse it verbatim.
                    AskChoice::Deny => match outcome.deny_reason {
                        Some(reason) => PermissionDecision::Deny { reason },
                        // Unreachable in practice (a prompt implies a rule match);
                        // fall back to the bare denial text.
                        None => PermissionDecision::Deny {
                            reason: "Permission denied".to_string(),
                        },
                    },
                    _ => PermissionDecision::Allow,
                }
            }
        }
    }
}
