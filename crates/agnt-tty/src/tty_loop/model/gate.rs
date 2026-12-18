//! The ask's card: the record that opens it and the decision that closes it.
//!
//! One card at a time, keyed on the request it names, so a press meant for a later ask
//! never settles the one an earlier record already ended.

// region:    --- Modules

use agnt_kernel::{PermissionDecision, PermissionRecord};

use crate::tty_loop::effect::Effect;
use crate::tty_loop::gate::GateModel;

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Fold a gate record: an ask opens its card, and the record that ends an
    /// ask collapses the card it drew.
    ///
    /// The collapse is keyed on the request the record names, not on its
    /// arrival: a card for a later ask stays on screen, because a press meant
    /// for it would otherwise settle the ask this record already ended.
    pub(super) fn fold_gate(&mut self, record: &PermissionRecord) {
        if let Some(gate) = GateModel::from_record(record) {
            self.gate = Some(gate);
            return;
        }
        if self
            .gate
            .as_ref()
            .is_some_and(|open| open.is_ended_by(record))
        {
            self.gate = None;
        }
    }

    /// Answer the open gate, or nothing when no gate is open.
    pub(super) fn settle_gate(&mut self, decision: PermissionDecision) -> Effect {
        let Some(gate) = self.gate.take() else {
            return Effect::None;
        };
        Effect::SettleGate(Box::new(gate.decided(decision)))
    }
}

// endregion: --- Methods
