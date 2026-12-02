//! The gate's own wait: the settle that must outlive the caller's drop.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use agnt_kernel::bus::{CancelEvent, OneshotRx, OneshotTx};
use agnt_kernel::{PermissionRecord, RequestId};

use crate::bus::{CancelRx, DispositionsTx, FactsTx, settle_permission};
use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;

use super::{lock_pending, wait_for_decision_timeout};

// region:    --- Support

/// What the gate's own task hands back to the caller that parked it.
///
/// Only a submitted decision belongs to the caller: the funnel that records it
/// needs the captured authorization decision and the session's grant cache.
/// The two endings nobody decided are settled by the task itself, and the
/// caller is told only why it stopped waiting.
pub(super) enum GateOutcome {
    Decided(ProtocolPermissionDecision),
    Cancelled,
    TimedOut,
}

/// The one gate a task settles: its entry on the shared map, the two concerns
/// a settle publishes on, and the identity the card showed.
pub(super) struct OpenGate {
    pub(super) pending: Arc<StdMutex<HashMap<String, OneshotTx<ProtocolPermissionDecision>>>>,
    pub(super) dispositions: DispositionsTx,
    pub(super) facts: FactsTx,
    pub(super) request_id: RequestId,
    pub(super) rule_identity: String,
}

/// How a gate ended when nobody decided it.
enum GateEnd {
    Cancelled,
    TimedOut,
}

impl OpenGate {
    /// Remove the entry, then publish the record that ends the gate.
    ///
    /// This task is the only settler of the two endings nobody decided, so the
    /// record publishes here and now — not at the turn's end.
    fn settle(self, end: GateEnd) {
        lock_pending(&self.pending).remove(self.request_id.as_str());
        let record = match end {
            GateEnd::Cancelled => PermissionRecord::Cancelled {
                request_id: self.request_id,
                rule_identity: self.rule_identity,
            },
            GateEnd::TimedOut => PermissionRecord::TimedOut {
                request_id: self.request_id,
            },
        };
        settle_permission(&self.dispositions, &self.facts, record);
    }
}

/// The gate's own wait, owned by a task of its own.
///
/// The caller's future sits inside the tool call's tree, which the wrapper's
/// cancel race may drop mid-poll. A dropped future runs no arm, so the settle
/// that clears the card cannot live there: this one owns everything the settle
/// needs and outlives the drop. It ends on the first event that ends the wait —
/// a submitted decision it hands back, a cancel, or the decision deadline.
pub(super) async fn await_gate_decision(
    mut rx: OneshotRx<ProtocolPermissionDecision>,
    mut cancel_rx: CancelRx,
    timeout_deadline: Option<tokio::time::Instant>,
    gate: OpenGate,
    outcome_tx: OneshotTx<GateOutcome>,
) {
    loop {
        tokio::select! {
            decision = &mut rx => {
                // The submitter removed the entry before it sent, so a decision
                // needs no settlement here: the caller's funnel publishes it.
                let _ = outcome_tx.send(GateOutcome::Decided(
                    decision.unwrap_or(ProtocolPermissionDecision::Deny),
                ));
                return;
            }
            event = cancel_rx.recv() => {
                if matches!(event, Ok(CancelEvent::Requested)) {
                    gate.settle(GateEnd::Cancelled);
                    let _ = outcome_tx.send(GateOutcome::Cancelled);
                    return;
                }
            }
            () = wait_for_decision_timeout(timeout_deadline) => {
                gate.settle(GateEnd::TimedOut);
                let _ = outcome_tx.send(GateOutcome::TimedOut);
                return;
            }
        }
    }
}
