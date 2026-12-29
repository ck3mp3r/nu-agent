//! The compaction trigger's meter: the usage a provider reported for the last
//! reply, the entry it counted through, and the request's fixed inputs.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rig::completion::Usage;
use rig::conversation::MessageId;
use rig_memory::Anchor;

// region:    --- Types

/// What the compaction decision meters the next request with.
///
/// The anchor is rig's: the usage the provider reported, and the entry it counted
/// through. The cells that make the pair are kept together so the decision reads
/// one consistent pair and the completion that settles writes the usage the
/// decision's entry describes.
///
/// The request's fixed inputs sit beside them, in a cell of their own: the
/// session's system preamble and its visible tool definitions, which no
/// compaction rewrites and so no reset forgets.
#[derive(Clone, Default)]
pub struct AnchorMeter {
    cell: Arc<Mutex<MeterCell>>,
    fixed: Arc<Mutex<FixedInputs>>,
}

/// The values the decision and the settled completion hand each other.
#[derive(Clone, Copy, Default)]
struct MeterCell {
    /// The usage a provider reported for the reply through `through`.
    anchor: Option<Anchor>,
    /// The last entry of the conversation that request sent.
    through: Option<MessageId>,
}

/// The parts of the next request that are no message: the session's system
/// preamble and its tool definitions, as JSON.
#[derive(Clone, Default)]
struct FixedInputs {
    /// The session's system preamble, `None` when the run carries none.
    system: Option<String>,
    /// The visible tool definitions, serialized as JSON, `None` when the agent
    /// exposes no tool.
    tools: Option<String>,
}

// endregion: --- Types

// region:    --- Implementations

impl AnchorMeter {
    /// The anchor the next decision meters with, `None` until a completion
    /// settles against a recorded request.
    pub fn anchor(&self) -> Option<Anchor> {
        self.lock_cell().anchor
    }

    /// Record the entry the run's request counts through, which a completion's
    /// usage lands on.
    pub fn record_request(&self, through: MessageId) {
        self.lock_cell().through = Some(through);
    }

    /// Record the usage a provider reported, through the entry the decision
    /// metered. A completion whose request the decision never recorded has no
    /// entry to anchor on, so nothing is anchored there.
    pub fn record_usage(&self, usage: Usage) {
        let mut cell = self.lock_cell();
        if let Some(through) = cell.through {
            cell.anchor = Some(Anchor { usage, through });
        }
    }

    /// Record the next request's fixed inputs: the session's system preamble,
    /// and the visible tool definitions as JSON.
    ///
    /// The runtime sets them where a turn composes both, so the trigger's
    /// estimate describes the request the agent sends and not its messages
    /// alone. `None` is an input the run does not carry.
    pub(crate) fn set_fixed_inputs(&self, system: Option<String>, tools: Option<String>) {
        let mut fixed = self.lock_fixed();
        *fixed = FixedInputs { system, tools };
    }

    /// The next request's fixed inputs, as the runtime last set them.
    pub(crate) fn fixed_inputs(&self) -> (Option<String>, Option<String>) {
        let fixed = self.lock_fixed();
        (fixed.system.clone(), fixed.tools.clone())
    }

    /// Forget the anchor: a compaction rewrote the context, so the reported
    /// usage no longer describes what the next request sends.
    ///
    /// A switch to another session resets it too: a count belongs to one
    /// conversation, so it never survives a switch to another. The fixed
    /// inputs stay: a compaction rewrites messages, never the preamble or the
    /// tool definitions.
    pub fn reset(&self) {
        *self.lock_cell() = MeterCell::default();
    }

    /// The cell, recovered if a writer panicked mid-update.
    fn lock_cell(&self) -> MutexGuard<'_, MeterCell> {
        self.cell.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The fixed inputs, recovered if a writer panicked mid-update.
    fn lock_fixed(&self) -> MutexGuard<'_, FixedInputs> {
        self.fixed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

// endregion: --- Implementations

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/hook/anchor_meter.rs"]
mod anchor_meter_test;

// endregion: --- Tests
