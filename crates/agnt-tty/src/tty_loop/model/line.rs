//! The press's own answer: what `Enter` submits, and what a highlighted row leaves as.
//!
//! The draft and the selector meet here: a row that confirms leaves as the selection
//! the mode applies, and the line's own state decides whether it applies at once or
//! waits for the turn that owns the line.

// region:    --- Modules

use crate::tty_loop::effect::{Effect, Selection};
use crate::tty_loop::selector::SelectorStep;

use super::LoopModel;
use super::submit;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Submit the draft: a turn, the queue, or the palette's chosen command.
    ///
    /// Enter on an empty line takes the turn's meaning while a turn runs: with
    /// prompts queued behind it, the press asks for the active turn to stop instead
    /// of doing nothing. The queue is left exactly as it stands — the prompts the
    /// user stacked are what the cancelled turn's settle drains.
    pub(super) fn submit(&mut self) -> Effect {
        if self.selector.is_some() {
            return self.choose();
        }
        if self.composer.locked() {
            if self.empty_line_cancels() {
                return self.cancel_turn();
            }
            let stamps = self.status.stamps();
            self.composer.queue_draft(stamps);
            return Effect::None;
        }
        let Some(prompt) = self.composer.submit() else {
            return Effect::None;
        };
        let request = self.request(prompt);
        self.start_turn(request)
    }

    /// Choose the highlighted row.
    ///
    /// The palette's query is the whole draft, so the argument a command was typed
    /// with rides there and never in a row's label: the draft is answered first, as
    /// the switch its argument names or as the line this surface runs no command
    /// for. A row that opens another pool restarts the selector over it — the model
    /// picker's second step carries its own level rows — and a row that confirms
    /// leaves as the selection the mode applies.
    ///
    /// Every submission leaves through [`Self::hand_over`], because the line's own
    /// state decides whether it applies at once or waits: a turn that owns the line
    /// holds the three the documentation defers (:952) back, and the status line says
    /// so.
    pub(super) fn choose(&mut self) -> Effect {
        let Some(selector) = self.selector.as_ref() else {
            return Effect::None;
        };
        let (kind, row) = (selector.kind(), selector.chosen().cloned());
        // The palette's query is the draft, so the draft is read before the line clears
        // and answered first. A picker that owns its query leaves the draft alone: the
        // line a launcher was opened over is still there when the action leaves.
        let drives_draft = kind.drives_draft();
        let draft = drives_draft.then(|| self.composer.draft().trim().to_string());
        if drives_draft {
            self.composer.clear();
        }
        if let Some(draft) = draft.as_deref()
            && let Some(selection) = submit::named_switch(draft)
        {
            self.selector = None;
            return self.hand_over(selection);
        }
        let Some(row) = row else {
            self.selector = None;
            return match draft.as_deref() {
                Some(draft) => self.hand_over(submit::unrun_submission(draft)),
                None => Effect::None,
            };
        };
        match row.step {
            Some(SelectorStep::Catalog(open)) => {
                self.selector = None;
                Effect::Open(open)
            }
            Some(SelectorStep::Carried { kind, options }) => {
                if let Some(selector) = &mut self.selector {
                    selector.restart(kind, options);
                }
                Effect::None
            }
            None => {
                self.selector = None;
                self.hand_over(Selection {
                    kind,
                    label: row.submission().to_string(),
                })
            }
        }
    }

    /// Step the open selector back to the pool it was opened from, keeping the row
    /// that pool's highlight stood on.
    ///
    /// A picker the line opened itself has no pool behind it, so the press closes it. The
    /// level step is the one pool with one behind it, which is what makes its `Esc` return
    /// to the model list the documentation promises (:1000).
    pub(super) fn step_back(&mut self) -> Effect {
        if let Some(selector) = &mut self.selector
            && selector.step_back()
        {
            return Effect::None;
        }
        self.close_selector();
        Effect::None
    }

    /// Close the open selector.
    ///
    /// The draft leaves with the pool whose query it was, and stays for one that owned its
    /// own: the launcher and the pickers edit a query of their own, so the line they were
    /// opened over comes back exactly as it was typed.
    pub(super) fn close_selector(&mut self) {
        let drives_draft = self
            .selector
            .as_ref()
            .is_some_and(|selector| selector.kind().drives_draft());
        self.selector = None;
        if drives_draft {
            self.composer.clear();
        }
    }
}

// endregion: --- Methods
