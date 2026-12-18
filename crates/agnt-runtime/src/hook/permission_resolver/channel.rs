//! The channel resolver: the ask leaves on the surface's own channel pair.
//!
//! The surface owns both ends — it draws the card the runtime publishes and
//! settles the decision the user chose — so this resolver learns nothing of the
//! terminal and the surface learns nothing of the authorization pipeline. The
//! bus is still the record's home: the ask is published through
//! [`PermissionGates::request_permission`], and the record the surface settles is
//! the one [`PermissionGates::settle_permission`] publishes.

use std::sync::Arc;

use serde_json::Value as JsonValue;

use agnt_kernel::bus::CancelEvent;
use agnt_kernel::{
    PermissionRecord, RequestId, ToolCall as KernelToolCall, ToolCallId as KernelCallId,
};

use crate::bus::{CancelTx, DispositionsTx, FactsTx, PermissionCard, PermissionGates};
use crate::hook::turn_tools::TurnToolLog;
use crate::plugin::PluginPreviews;
use crate::protocol::event::PermissionRequestContext;
use crate::tools::authz::{
    AskApprovalHook, AskChoice, AskContext, PermissionsConfig, SessionGrantCache,
};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::{
    AuthorizationFlowContext, AuthorizationGate, McpToolRegistry, ToolSource,
};
use crate::types::{CallId, ToolCall, ToolFunction, ToolName};

use super::{
    AsyncPermissionResolver, DECISION_TIMED_OUT_DENY_REASON, PermissionDecision,
    TURN_CANCELLED_DENY_REASON, ask_context_for, publish_auto_resolved, resolve_tool_source,
    stamp_gate, summarize_ask_payload, wait_for_decision_timeout,
};

// region:    --- Types

/// The gate's two ends, as the surface hands them over.
///
/// The surface's ends are std channels because the loop that reads them is not
/// async: the asks a card is drawn from leave on the ask channel, and the record
/// the user settled comes back on the answer channel. One thread pumps the
/// answers onto the tokio receiver held here, so the resolver awaits an answer
/// without blocking an executor thread; the pump ends when the surface drops its
/// end.
#[derive(Clone)]
pub struct GateChannels {
    asks: std::sync::mpsc::Sender<PermissionRecord>,
    answers: Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<PermissionRecord>>>,
}

/// The channel resolver: the ask leaves on the surface's ask channel and the
/// record the surface settles is the answer.
///
/// A call the policy resolved without asking is narrated here, exactly as the
/// policy resolver narrates it. A call the policy asked for is published as a
/// card on the surface's channel: the loop draws it, the user answers it, and
/// the record that comes back is forwarded to the bus and mapped to the choice
/// the authorization gate applies.
#[derive(Clone)]
pub(crate) struct ChannelGatePermissionResolver {
    /// The surface's two ends.
    pub(crate) channels: GateChannels,
    pub(crate) permissions: Arc<PermissionsConfig>,
    pub(crate) session_grants: Arc<std::sync::Mutex<SessionGrantCache>>,
    pub(crate) closure_registry: Arc<ClosureRegistry>,
    pub(crate) mcp_registry: Arc<McpToolRegistry>,
    /// Working directory used to resolve relative paths when the gate builds a
    /// call's card. Must match the cwd the tool handlers use —
    /// `std::env::current_dir()` is the plugin process cwd, which is frozen at
    /// plugin spawn and diverges from the session cwd after a `cd`.
    pub(crate) cwd: std::path::PathBuf,
    /// The pre-gate card producers the session's plugins declare, keyed by tool
    /// name. Empty for a session that loaded no plugin, and for a plugin tool
    /// whose manifest names no `preview`: such a call has no card.
    pub(crate) previews: PluginPreviews,
    /// The turn's tool log, when the chain wired one: the narration this
    /// resolver publishes is carried onto the call's record here, so the settle
    /// writes the facts the call actually narrated.
    pub(crate) turn_tools: Option<Arc<TurnToolLog>>,
}

/// The hook the gate asks: it publishes the card the surface draws and waits for
/// the record the surface settles.
struct GateAskHook {
    channels: GateChannels,
    permissions: Arc<PermissionsConfig>,
    dispositions: DispositionsTx,
    facts: FactsTx,
    cancel: CancelTx,
    turn_tools: Option<Arc<TurnToolLog>>,
    call_id: CallId,
    /// The call's arguments exactly as the model passed them: the card's
    /// identity is derived from them, and the surface prints what this holds.
    raw_arguments: String,
    /// The card's producers: the cwd a relative path resolves against, and the
    /// previews the session's plugins declare. Asked for every call this resolver
    /// draws a card for — the ask, and the record a policy resolution publishes.
    cwd: std::path::PathBuf,
    previews: PluginPreviews,
    /// Whether the policy asked. A call the policy resolved opens no card, so the
    /// resolver narrates that resolution itself, with the card it computes.
    asked: bool,
    /// How the wait ended when nobody answered it: the rule's own denial text
    /// cannot tell a timeout from the user's "no", so the ending is recorded
    /// here as the data it is.
    unanswered: Option<Unanswered>,
}

/// How a wait for an answer ended when nobody answered it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unanswered {
    /// The decision deadline passed with the card still open.
    TimedOut,
    /// The turn was cancelled under the ask.
    Cancelled,
}

impl Unanswered {
    /// The model-facing reason, on the documented `"Permission denied"` prefix.
    fn deny_reason(self) -> &'static str {
        match self {
            Self::TimedOut => DECISION_TIMED_OUT_DENY_REASON,
            Self::Cancelled => TURN_CANCELLED_DENY_REASON,
        }
    }
}

/// One open ask, and the settle its end owes the bus.
///
/// The caller's future is part of the tool call's tree, which the wrapper's
/// cancel race may drop mid-poll. A dropped future runs no arm, so the settle
/// that clears the card cannot wait for the end the hook names: this guard
/// publishes `Cancelled` when the wait ends any other way, and every path that
/// ends the wait itself stands the guard down first.
struct OpenAsk {
    dispositions: DispositionsTx,
    facts: FactsTx,
    /// The surface's ask channel: the record that ends an ask also goes here,
    /// so the card the surface drew collapses with it.
    asks: std::sync::mpsc::Sender<PermissionRecord>,
    request_id: RequestId,
    rule_identity: String,
    settled: bool,
}

// endregion: --- Types

// region:    --- Constructors

impl GateChannels {
    /// Bind the mode's channel pair: asks leave on `asks`, and the answer pump
    /// reads `answers`.
    ///
    /// A pump that cannot start is logged and the session runs on: the answers
    /// are then already closed, so every ask settles as cancelled — a denial,
    /// never a hang.
    pub fn new(
        asks: std::sync::mpsc::Sender<PermissionRecord>,
        answers: std::sync::mpsc::Receiver<PermissionRecord>,
    ) -> Self {
        let (answer_tx, answer_rx) = tokio::sync::mpsc::unbounded_channel();
        let pumped = std::thread::Builder::new()
            .name("gate-answers".to_string())
            .spawn(move || {
                while let Ok(record) = answers.recv() {
                    if answer_tx.send(record).is_err() {
                        return;
                    }
                }
            });
        if let Err(err) = pumped {
            log::warn!("the gate's answers are not pumped: every ask will be denied ({err})");
        }
        Self {
            asks,
            answers: Arc::new(tokio::sync::Mutex::new(answer_rx)),
        }
    }
}

// endregion: --- Constructors

// region:    --- Methods

impl OpenAsk {
    /// Publish the record that ends this ask, and stand the guard down.
    fn settle(&mut self, record: PermissionRecord) {
        self.settled = true;
        (&self.dispositions, &self.facts).settle_permission(record);
    }

    /// End the ask with a record the resolver authored — nobody answered it —
    /// and hand that same record to the surface.
    ///
    /// The bus closes the gate; the surface collapses the card it drew from the
    /// same record, instead of keeping a card open for an ask that can no longer
    /// be answered. A later press would otherwise answer a dead ask.
    fn settle_unanswered(&mut self, record: PermissionRecord) {
        self.settle(record.clone());
        let _ = self.asks.send(record);
    }

    /// End the ask the way an unanswered card ends: no one decided it.
    fn settle_cancelled(&mut self) {
        self.settle_unanswered(PermissionRecord::Cancelled {
            request_id: self.request_id.clone(),
            rule_identity: self.rule_identity.clone(),
        });
    }
}

impl GateAskHook {
    /// The card this call's producer computes — an edit's planned diff, the `nu`
    /// command the call will run, a plugin's own render — so the surface draws it
    /// under the question, and so a resolution the policy reached without one
    /// carries the same card on its record. A call whose producer computes none
    /// has no card, and the surface draws the summary alone.
    async fn card(&self, tool_name: &str, args: &JsonValue) -> PermissionCard {
        let ask_context = ask_context_for(tool_name, args, &self.cwd, &self.previews).await;
        PermissionCard {
            shows_preview: ask_context.shows_preview,
            content: ask_context.preview,
        }
    }
}

// endregion: --- Methods

// region:    --- Trait Implementations

impl Drop for OpenAsk {
    fn drop(&mut self) {
        if !self.settled {
            self.settle_cancelled();
        }
    }
}

impl AskApprovalHook for GateAskHook {
    async fn choose(
        &mut self,
        decision: &crate::tools::authz::PermissionDecision,
        tool_name: &str,
        source: ToolSource,
        args: &JsonValue,
        _ask_context: &AskContext,
    ) -> AskChoice {
        self.asked = true;
        let context = PermissionRequestContext {
            call: KernelToolCall::new(tool_name, source, &self.raw_arguments),
            mode: args
                .get("mode")
                .and_then(JsonValue::as_str)
                .map(ToString::to_string),
            matched_rule_identity: decision.matched_rule.identity.clone(),
            scope: decision.matched_rule.scope.to_string(),
            target_field: decision.matched_rule.target_field.clone(),
            pattern: decision.matched_rule.pattern.clone(),
            summary: summarize_ask_payload(args),
        };
        // The content the ask's own producer computes, so the surface draws it
        // under the question. A call whose producer computes none has no card,
        // and the surface draws the summary alone.
        let card = self.card(tool_name, args).await;
        let Ok((request_id, record)) =
            (&self.dispositions, &self.facts).request_permission(context, card)
        else {
            return AskChoice::Deny;
        };
        stamp_gate(&self.turn_tools, &self.call_id, record.clone());
        // Subscribe before the card leaves: a cancel sent in response to the card
        // must be observed, and a subscriber only sees events sent after it
        // subscribed.
        let mut cancel_rx = self.cancel.subscribe();
        if self.channels.asks.send(record).is_err() {
            // No surface draws the card, so no one can answer it.
            (&self.dispositions, &self.facts).settle_permission(PermissionRecord::Cancelled {
                request_id,
                rule_identity: decision.matched_rule.identity.clone(),
            });
            return AskChoice::Deny;
        }

        let mut open = OpenAsk {
            dispositions: self.dispositions.clone(),
            facts: self.facts.clone(),
            asks: self.channels.asks.clone(),
            request_id: request_id.clone(),
            rule_identity: decision.matched_rule.identity.clone(),
            settled: false,
        };
        let deadline = self
            .permissions
            .decision_timeout()
            .map(|timeout| tokio::time::Instant::now() + timeout);
        let mut answers = self.channels.answers.lock().await;
        loop {
            tokio::select! {
                event = cancel_rx.recv() => {
                    if matches!(event, Ok(CancelEvent::Requested)) {
                        // The wait ends here; the guard settles the card nobody
                        // answered.
                        self.unanswered = Some(Unanswered::Cancelled);
                        return AskChoice::Deny;
                    }
                }
                () = wait_for_decision_timeout(deadline) => {
                    self.unanswered = Some(Unanswered::TimedOut);
                    open.settle_unanswered(PermissionRecord::TimedOut {
                        request_id: request_id.clone(),
                    });
                    return AskChoice::Deny;
                }
                received = answers.recv() => {
                    let Some(record) = received else {
                        // The surface is gone: no answer can arrive.
                        open.settle_cancelled();
                        return AskChoice::Deny;
                    };
                    let PermissionRecord::Decided {
                        request_id: answered,
                        decision: answer,
                        ..
                    } = &record
                    else {
                        // Nothing but a decision ends an ask.
                        continue;
                    };
                    // An answer to another ask — a card answered after its own
                    // ask was settled — is not this ask's decision.
                    if *answered != open.request_id {
                        continue;
                    }
                    let choice = AskChoice::from(*answer);
                    // The record the surface settled is the one the bus publishes.
                    open.settle(record);
                    return choice;
                }
            }
        }
    }
}

impl AsyncPermissionResolver for ChannelGatePermissionResolver {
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
        let channels = self.channels.clone();
        let dispositions = dispositions.clone();
        let facts = facts.clone();
        let cancel = cancel.clone();
        let turn_tools = self.turn_tools.clone();
        let cwd = self.cwd.clone();
        let previews = self.previews.clone();

        async move {
            let args_json: JsonValue = serde_json::from_str(&arguments)
                .unwrap_or(JsonValue::Object(serde_json::Map::new()));
            let call_id = tool_call_id.unwrap_or_else(|| "synthetic".to_string());
            let call_key = CallId::from_wire(call_id);
            let source = resolve_tool_source(&tool_name, &closure_registry, &mcp_registry);
            let Ok(tool_name_typed) = ToolName::new(tool_name.clone()) else {
                return PermissionDecision::Deny {
                    reason: "Permission denied: empty tool name".to_string(),
                };
            };
            let tool_call = ToolCall::new(
                call_key.clone(),
                ToolFunction::new(tool_name_typed, args_json),
            );
            let flow_context = AuthorizationFlowContext {
                ask_context: AskContext::default(),
            };
            let mut hook = GateAskHook {
                channels,
                permissions: Arc::clone(&permissions),
                dispositions: dispositions.clone(),
                facts: facts.clone(),
                cancel,
                turn_tools: turn_tools.clone(),
                call_id: call_key.clone(),
                raw_arguments: arguments.clone(),
                cwd,
                previews,
                asked: false,
                unanswered: None,
            };

            let outcome = AuthorizationGate::new(&permissions, session_grants, &flow_context)
                .enforce(&tool_call, source, &mut hook)
                .await;

            if !hook.asked {
                // The policy resolved without a card: no surface drew one, so this
                // record is the card's only carrier. It carries what the call's
                // producer computes, exactly as the ask path does, so a
                // policy-allowed `edit` draws its diff on the surface that folds
                // the record.
                let args = JsonValue::Object(tool_call.function.arguments.clone());
                let card = hook.card(&tool_name, &args).await;
                let record = publish_auto_resolved(
                    &dispositions,
                    &facts,
                    &outcome,
                    card,
                    KernelCallId::new(&tool_name, &arguments),
                );
                stamp_gate(&turn_tools, &call_key, record);
            }

            match (hook.unanswered, outcome.deny_reason) {
                // A wait that ended without an answer names why: the rule's own
                // denial text cannot tell a timeout from the user's "no".
                (Some(unanswered), _) => PermissionDecision::Deny {
                    reason: unanswered.deny_reason().to_string(),
                },
                (None, Some(reason)) => PermissionDecision::Deny { reason },
                (None, None) => PermissionDecision::Allow,
            }
        }
    }
}

// endregion: --- Trait Implementations
