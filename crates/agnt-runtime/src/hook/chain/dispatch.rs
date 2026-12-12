//! The dispatch gate: the cancel, sub-turn, doom-loop, circuit-breaker, and
//! permission checks a tool call passes before it runs.

use rig::agent::{DispatchAction, DispatchEvent, HookContext};
use rig::error::ErrorKind;
use rig::wasm_compat::WasmCompatSend;

use agnt_kernel::{SessionRecord, StopCause, ToolCall as StreamToolCall, ToolRecord};

use crate::hook::permission_resolver::{
    AsyncPermissionResolver, PermissionDecision, resolve_tool_source,
};
use crate::types::ToolName;

use super::HookChain;
use super::not_run::CANCELLED_STOP_REASON;

impl<P: AsyncPermissionResolver> HookChain<P> {
    /// Steer or refuse the pending tool call, in the documented gate order.
    pub(super) fn gate_dispatch(
        &self,
        _ctx: &HookContext,
        event: DispatchEvent<'_>,
    ) -> impl std::future::Future<Output = DispatchAction> + WasmCompatSend {
        // `on_dispatch` is unified: it fires for tool calls and completions.
        // Only tool calls are steered here; a completion dispatch proceeds
        // without consuming any per-tool state (including the cancel signal).
        let tool_name = event.tool_name().map(str::to_string);
        let args = event.tool_args().map(str::to_string);
        let tool_call_id = event.call_id.map(|id| id.to_string());
        let stop = self.stop.clone();

        // Record the call before any gate runs. A stop that lands mid-batch
        // drops the stream, and this record is what keeps the call once rig's
        // history loses it. The cancel check below keeps its order.
        if let Some(name) = tool_name.as_deref()
            && let Some(call_id) = event.call_id
            && let Ok(name) = ToolName::new(name)
        {
            self.turn_tools
                .record_call(call_id.clone(), name, args.clone().unwrap_or_default());
        }

        // Pre-compute all synchronous checks and capture values for the async
        // block. Each is guarded on `tool_name` so a completion dispatch
        // neither consumes the cancel event nor advances the sub-turn cap.
        let cancelled = tool_name.is_some() && self.is_cancelled();
        let subturn_action = tool_name
            .as_deref()
            .and_then(|name| self.subturn.check_and_increment(name));
        let circuit_action = tool_name
            .as_deref()
            .and_then(|name| self.circuit.check_server_enabled(name, &self.mcp_registry));
        let source = tool_name
            .as_deref()
            .map(|name| resolve_tool_source(name, &self.closure_registry, &self.mcp_registry))
            .unwrap_or(crate::tools::handler::ToolSource::Unknown);

        let permission = self.permission.clone();
        let bus = self.bus.clone();

        async move {
            let Some(tool_name) = tool_name else {
                return DispatchAction::proceed();
            };
            let args = args.unwrap_or_default();

            log::trace!("on_dispatch: tool={tool_name}");

            // The record stream opens the pair with the call as data:
            // identity, name, source, arguments — never the rendered line. It
            // is published before every arm below: an arm that skips the call
            // is settled by rig's own skipped outcome, which needs a started
            // record to close, and an arm that stops the run pairs this record
            // itself because the stop fails the dispatch before `on_outcome`.
            let call = StreamToolCall::new(tool_name.clone(), source, args.clone());
            // The clock measures the call's record lifetime, so it starts with
            // the record. The gate wait is part of it: the call is bounded by
            // the two records, not by the tool body alone.
            self.tool_clock.start(call.id());
            let _ = bus
                .stream()
                .publish(SessionRecord::Tool(ToolRecord::Started { call }));

            if cancelled {
                // The stop fails the dispatch before `on_outcome`, so the
                // started record above has no outcome to settle it: this pair
                // carries the completion the denied call would otherwise lack.
                self.emit_cancelled_dispatch(&tool_name, source, &args)
                    .await;
                stop.narrate(
                    bus.stream(),
                    StopCause::UserCancelled,
                    CANCELLED_STOP_REASON,
                );
                return DispatchAction::stop(CANCELLED_STOP_REASON);
            }
            if let Some(action) = subturn_action {
                return action;
            }
            let doom_action = if self.repetition_guard {
                self.doom
                    .check_and_record(&tool_name, &args, bus.narration(), bus.stream(), &stop)
                    .await
            } else {
                None
            };
            if let Some(action) = doom_action {
                // A stop detection ends the run: the dispatch fails before
                // `on_outcome`, so the started record above would never settle.
                // The not-run completion pairs it, as the cancel arm's does. A
                // steering detection is a skip rig settles itself.
                if action.stops_the_run() {
                    self.emit_cancelled_dispatch(&tool_name, source, &args)
                        .await;
                }
                return action;
            }
            if let Some(action) = circuit_action {
                return action;
            }

            let decision = permission
                .resolve(
                    &tool_name,
                    &args,
                    tool_call_id,
                    bus.dispositions(),
                    bus.facts(),
                    bus.cancel(),
                )
                .await;
            match decision {
                PermissionDecision::Allow => DispatchAction::proceed(),
                // A policy denial is a skip, and rig settles a skip itself: the
                // gate published the started record above, so `on_outcome`
                // closes it with the reason as the result text. This arm
                // publishes no completion — one settle per call.
                //
                // The gate's own record carries the card: a policy denial
                // published `PermissionRecord::AutoResolved` before the call
                // settled, so the drawer joins the content by call id.
                PermissionDecision::Deny { reason } => DispatchAction::skip(reason),
            }
        }
    }
}

// region:    --- Support

/// Whether a gate action ends the run instead of skipping the call.
///
/// rig's contract: a tool-call denial of kind `Cancelled` cancels the run and
/// never reaches a handler or an outcome; any other denial resolves as the
/// skipped (or refused) result the model sees, which `on_outcome` settles. The
/// distinction decides whether a started record needs a completion published
/// beside it.
trait GateAction {
    /// Whether the action ends the run.
    fn stops_the_run(&self) -> bool;
}

impl GateAction for DispatchAction {
    fn stops_the_run(&self) -> bool {
        matches!(self, Self::Deny(report) if report.kind == ErrorKind::Cancelled)
    }
}

// endregion: --- Support
