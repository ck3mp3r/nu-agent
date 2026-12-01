//! One turn's figures, folded from that turn's ordered stream records.
//!
//! The fold is the only place the `on_turn_completed` payload's counts come
//! from, so a live observation and a replayed one agree.

// region:    --- Modules

use agnt_kernel::records::Usage;
use serde_json::{Value, json};

// endregion: --- Modules

// region:    --- Types

/// One turn's figures, folded from that turn's ordered stream records.
///
/// The stream carries the turn's own calls and their usage, so the fold is the
/// only place the `on_turn_completed` payload's counts come from and a live
/// observation and a replayed one agree. `TurnStarted` begins a new fold.
#[derive(Debug, Default)]
pub(crate) struct TurnFold {
    tool_calls: usize,
    input_tokens: u64,
    output_tokens: u64,
    total_tokens: Option<u64>,
    cost: Option<f64>,
    cost_complete: bool,
}

// endregion: --- Types

// region:    --- TurnFold

impl TurnFold {
    /// Take one call's usage into the turn's sums.
    pub(super) fn add_usage(&mut self, usage: &Usage) {
        self.input_tokens += usage.input_tokens;
        self.output_tokens += usage.output_tokens;
        if let Some(total) = usage.total_tokens {
            self.total_tokens = Some(self.total_tokens.unwrap_or(0) + total);
        }
        if let Some(cost) = usage.cost {
            self.cost = Some(self.cost.unwrap_or(0.0) + cost);
            self.cost_complete = usage.cost_complete;
        }
    }

    /// Count one dispatched call into the turn.
    pub(super) fn add_tool_call(&mut self) {
        self.tool_calls += 1;
    }

    /// The turn's counts, with the wall clock its end reported.
    pub(super) fn payload(&self, duration_ms: u64) -> Value {
        json!({
            "tool_calls": self.tool_calls,
            "input_tokens": self.input_tokens,
            "output_tokens": self.output_tokens,
            "total_tokens": self.total_tokens,
            "cost": self.cost,
            "cost_complete": self.cost_complete,
            "duration_ms": duration_ms,
        })
    }
}

// endregion: --- TurnFold
