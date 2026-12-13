//! The token totals one turn has reported so far.

use agnt_kernel::Usage;

/// One turn's token totals, folded from the calls it ran.
///
/// The fold is drawer state, not a record: no record carries a turn's summed
/// cost, and the standing log states one line per turn however many calls it ran.
/// A fact the wire never reported stays absent — an invented zero is not a total.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct TokenTotals {
    input: u64,
    output: u64,
    total: Option<u64>,
    thinking: Option<u64>,
    calls: usize,
}

// region:    --- TokenTotals: Impls

impl TokenTotals {
    /// Fold one call's usage into the turn's running totals.
    pub(super) fn fold(&mut self, usage: &Usage) {
        self.input += usage.input_tokens;
        self.output += usage.output_tokens;
        self.total = plus(self.total, usage.total_tokens);
        self.thinking = plus(self.thinking, usage.reasoning_tokens);
        self.calls += 1;
    }

    /// Take the turn's totals, leaving the fold empty for the next turn.
    ///
    /// `None` when the turn ran no call that reported usage: a turn with nothing
    /// to total prints nothing.
    pub(super) fn drained(&mut self) -> Option<Usage> {
        if self.calls == 0 {
            return None;
        }
        let usage = Usage {
            input_tokens: self.input,
            output_tokens: self.output,
            total_tokens: self.total,
            reasoning_tokens: self.thinking,
            cost: None,
            cost_complete: false,
        };
        *self = Self::default();
        Some(usage)
    }
}

// endregion: --- TokenTotals: Impls

// region:    --- Support

/// The sum of two optional counts: absent on both sides stays absent, and a side
/// that reported nothing adds nothing.
fn plus(left: Option<u64>, right: Option<u64>) -> Option<u64> {
    match (left, right) {
        (Some(left), Some(right)) => Some(left + right),
        (Some(left), None) => Some(left),
        (None, right) => right,
    }
}

// endregion: --- Support
