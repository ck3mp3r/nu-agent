//! Async permission resolution trait and its implementations.
//!
//! - [`PolicyPermissionResolver`]: TTY/non-interactive mode — pure policy evaluation, returns immediately.
//! - [`InteractivePermissionResolver`]: TUI mode — publishes a `PermissionRecord::Requested` on
//!   `bus.dispositions()` and awaits the user's decision via a oneshot channel.
//! - `ChannelGatePermissionResolver`: the surface hosts the gate — publishes the card on its
//!   ask channel and awaits the record the surface settles on its answer channel.

// region:    --- Modules

mod channel;
mod gate;
mod interactive;
mod policy;

pub(crate) use channel::ChannelGatePermissionResolver;
pub use channel::GateChannels;
pub use interactive::InteractivePermissionResolver;
pub use policy::PolicyPermissionResolver;

// endregion: --- Modules

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};

use serde_json::Value as JsonValue;

use agnt_kernel::bus::OneshotTx;
use agnt_kernel::{AutoResolution, PermissionRecord, ToolCallId as KernelCallId};

use crate::bus::{CancelTx, DispositionsTx, FactsTx, PermissionCard, PermissionGates};
use crate::hook::turn_tools::TurnToolLog;
use crate::plugin::PluginPreviews;
use crate::types::CallId;

use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;
use crate::tools::authz::{AskContext, SessionGrantCache};
use crate::tools::closure::ClosureRegistry;
use crate::tools::handler::{AuthzOutcome, McpToolRegistry, ToolSource, pre_authorize_fs_tool};
use agnt_kernel::BuiltinKind;

pub(crate) fn resolve_tool_source(
    name: &str,
    closures: &ClosureRegistry,
    mcp: &McpToolRegistry,
) -> ToolSource {
    if closures.get(name).is_some() {
        ToolSource::Closure
    } else if name.parse::<BuiltinKind>().is_ok() {
        ToolSource::Builtin
    } else if mcp.contains(name) {
        ToolSource::Mcp
    } else {
        ToolSource::Unknown
    }
}

/// Permission decision returned by the async resolver (and from driver to hook).
///
/// `Deny` carries the model-facing denial reason. The reason always starts
/// with `"Permission denied"` and identifies the matched rule by identity and
/// scope, so session rehydration and hook consumers can recognise a denial by
/// its prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow,
    Deny {
        /// Model-facing denial reason; starts with `"Permission denied"`.
        reason: String,
    },
}

/// Denial reason used when a turn cancel arrives while a permission request is
/// still pending. Keeps the documented `"Permission denied"` prefix contract.
pub(super) const TURN_CANCELLED_DENY_REASON: &str = "Permission denied: turn cancelled by user";

/// Denial reason used when no decision arrives within the configured decision
/// timeout. Keeps the documented `"Permission denied"` prefix contract.
pub(super) const DECISION_TIMED_OUT_DENY_REASON: &str = "Permission denied: decision timed out";
// ---------------------------------------------------------------------------

/// Summarize tool call payload for display in permission prompts.
///
/// The text is the question a card asks, authored here; how the card draws it
/// is the drawer's business, so no glyph of the card rides in it.
pub(super) fn summarize_ask_payload(args: &JsonValue) -> String {
    let compact = serde_json::to_string(args).unwrap_or_else(|_| "{}".to_string());
    if compact.chars().count() > 240 {
        let mut prefix = compact.chars().take(240).collect::<String>();
        prefix.push('…');
        return prefix;
    }
    compact
}

/// The card the call `tool_name` makes with `args` has, as its producer computes
/// it.
///
/// This is the one place the gate's card is computed, so every resolver that draws
/// a card draws the same one. A builtin that plans a preview computes it without
/// an engine — an `edit`'s diff against the file on disk, the `nu` command the
/// call will run. A tool whose plugin manifest declares a `preview` renders its
/// own. Every other call has no card, and a producer that fails or declares
/// nothing answers the empty card: the gate still runs, and the surface draws the
/// ask's summary alone.
pub(super) async fn ask_context_for(
    tool_name: &str,
    args: &JsonValue,
    cwd: &std::path::Path,
    previews: &PluginPreviews,
) -> AskContext {
    let builtin = tool_name
        .parse::<BuiltinKind>()
        .ok()
        .and_then(|kind| {
            args.as_object()
                .and_then(|args| pre_authorize_fs_tool(Some(kind), args, cwd))
        })
        .map(|output| output.ask_context);
    match builtin {
        Some(ask_context) => ask_context,
        None => previews
            .ask_context(tool_name, args)
            .await
            .unwrap_or_default(),
    }
}

/// Hand the gate narration a resolver just published to the turn's log.
///
/// The resolver mints the record and publishes it; the same value goes onto the
/// call's record, so the settle derives the gate facts from the narration the
/// call produced instead of a copy made somewhere else. A resolver with no log
/// (a test double, or a chain that never wired one) carries nothing.
pub(super) fn stamp_gate(
    turn_tools: &Option<Arc<TurnToolLog>>,
    call_id: &CallId,
    record: PermissionRecord,
) {
    if let Some(turn_tools) = turn_tools {
        turn_tools.record_gate(call_id, record);
    }
}

/// Publish the policy-resolved-without-prompting record for `outcome`.
///
/// `action` is `Deny` when the gate produced a denial reason, `Allow`
/// otherwise. `reason` carries the denial reason and is `None` on allow. The
/// card content the producer computed rides the record, so the drawer joins it
/// to the call by the id it names.
pub(super) fn publish_auto_resolved(
    dispositions: &DispositionsTx,
    facts: &FactsTx,
    outcome: &AuthzOutcome,
    card: PermissionCard,
    call_id: KernelCallId,
) -> PermissionRecord {
    let action = if outcome.deny_reason.is_some() {
        AutoResolution::Deny
    } else {
        AutoResolution::Allow
    };
    (dispositions, facts).auto_resolve_permission(PermissionRecord::AutoResolved {
        rule_identity: outcome.decision.matched_rule.identity.clone(),
        action,
        reason: outcome.deny_reason.clone(),
        call_id: Some(call_id),
        shows_preview: card.shows_preview,
        preview: card.content,
    })
}

/// Resolve once the decision deadline passes. A `None` deadline never resolves,
/// so a disabled timeout leaves the request waiting indefinitely.
pub(super) async fn wait_for_decision_timeout(deadline: Option<tokio::time::Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}

// ---------------------------------------------------------------------------
// AsyncPermissionResolver trait
// ---------------------------------------------------------------------------

/// Resolves tool call permission decisions asynchronously.
///
/// - TUI mode: publishes the gate record on the bus and awaits the user's
///   decision via a oneshot channel.
/// - TTY mode: evaluates policy inline and returns immediately.
pub trait AsyncPermissionResolver: Clone + Send + Sync + 'static {
    /// Hand the resolver the turn's tool log, so the narration it publishes
    /// rides the call's own record into the settle.
    ///
    /// A resolver that publishes no narration keeps the default and carries
    /// nothing: the log is where a gate's facts reach persistence, not where a
    /// gate is decided.
    fn set_turn_log(&mut self, _turn_log: Arc<TurnToolLog>) {}

    fn resolve(
        &self,
        tool_name: &str,
        arguments: &str,
        tool_call_id: Option<String>,
        dispositions: &DispositionsTx,
        facts: &FactsTx,
        cancel: &CancelTx,
    ) -> impl std::future::Future<Output = PermissionDecision> + Send;
}

/// The pending-request map, recovered if a submitter panicked mid-insert.
pub(super) fn lock_pending(
    pending: &Arc<StdMutex<HashMap<String, OneshotTx<ProtocolPermissionDecision>>>>,
) -> MutexGuard<'_, HashMap<String, OneshotTx<ProtocolPermissionDecision>>> {
    pending.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The session grant cache, recovered if a grant write panicked mid-update.
pub(super) fn lock_session_grants(
    session_grants: &Arc<StdMutex<SessionGrantCache>>,
) -> MutexGuard<'_, SessionGrantCache> {
    session_grants
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

// endregion: --- Support

#[cfg(test)]
#[path = "../../../test/hook/permission_resolver.rs"]
pub(crate) mod permission_resolver_test;
