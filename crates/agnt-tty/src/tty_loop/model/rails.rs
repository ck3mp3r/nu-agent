//! The reasoning rail through the model: the toggle, the fold, and the state an
//! arrival keeps paintable.
//!
//! A rail lives in the live tail the loop keeps — the entries the running turn's
//! fold still owns — and the loop names one by the fold index of its entry. The
//! rows already scrolled into the terminal's history are the terminal's, so a rail
//! that left the tail is forgotten rather than toggled: a press that cannot draw is
//! not a press the surface should answer.

// region:    --- Modules

use agnt_render::transcript::entry::TranscriptEntry;

use crate::tty_loop::effect::Effect;

use super::LoopModel;

// endregion: --- Modules

// region:    --- Methods

impl LoopModel {
    /// Keep only the rails this arrival's tail still holds open.
    ///
    /// A rail is named by the fold index of the entry it belongs to, and that index
    /// is never re-named by a later entry, so the only state an arrival can strand is
    /// a rail that left the tail. Such a rail is not paintable — its rows are the
    /// terminal's history now — so it is dropped here instead of folding a press that
    /// cannot draw.
    pub(super) fn retain_paintable_rails(&mut self) {
        let tail = &self.tail;
        self.expanded.retain(|index| {
            tail.iter()
                .any(|block| block.index == *index && block.entry.as_ref().is_some_and(is_rail))
        });
    }

    /// The rail the surface toggles: the newest rail in the tail, which is the call
    /// the eye is on. A tail with no rail — no thinking element yet — has none.
    fn current_rail(&self) -> Option<usize> {
        self.tail
            .iter()
            .rev()
            .filter(|block| block.entry.as_ref().is_some_and(is_rail))
            .map(|block| block.index)
            .next()
    }

    /// Toggle the current rail: open it, or close it back to its one-liner.
    pub(super) fn toggle_rail(&mut self) -> Effect {
        let Some(index) = self.current_rail() else {
            return Effect::None;
        };
        match self.expanded.iter().position(|open| *open == index) {
            Some(position) => {
                self.expanded.remove(position);
            }
            None => self.expanded.push(index),
        }
        Effect::None
    }

    /// Fold the most recent open rail of the tail, one rail per press.
    ///
    /// The most recent rail is the one the eye is on, so the tail is walked from its
    /// end: the first open rail that walk meets is the one a press closes. Nothing is
    /// settled and no status moves — closing a rail is selection state alone. Answers
    /// whether a rail closed, which is what tells a press to go on to the surface's
    /// own Esc.
    pub(super) fn fold_latest_rail(&mut self) -> bool {
        let Some(index) = self
            .tail
            .iter()
            .rev()
            .filter(|block| block.entry.as_ref().is_some_and(is_rail))
            .map(|block| block.index)
            .find(|index| self.expanded.contains(index))
        else {
            return false;
        };
        self.expanded.retain(|open| *open != index);
        true
    }
}

// endregion: --- Methods

// region:    --- Support

/// Whether `entry` is a reasoning rail: the one entry family a surface opens.
pub(super) fn is_rail(entry: &TranscriptEntry) -> bool {
    matches!(entry, TranscriptEntry::Reasoning(_))
}

// endregion: --- Support
