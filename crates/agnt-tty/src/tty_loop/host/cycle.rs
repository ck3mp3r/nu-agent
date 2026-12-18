//! The cycle: one message read, folded, painted, and handed to the executor for its
//! effect.

// region:    --- Modules

use std::io::Write;

use agnt_kernel::{PromptRecord, SessionRecord};

use crate::renderer::{RenderInput, UiRenderer};
use crate::tty_loop::effect::{Effect, LoopFlow};
use crate::tty_loop::msg::{LoopMsg, TurnRequest};
use crate::tty_loop::view::{view_command_unrun, view_switch_report};

use super::LoopHost;
use super::tick::next_message;

// endregion: --- Modules

// region:    --- Methods

impl<W: Write> LoopHost<W> {
    /// Read, fold, execute, paint — one message per turn of the cycle.
    pub(crate) fn run(
        &mut self,
        mut execute: impl FnMut(Effect) -> LoopFlow,
    ) -> Result<(), String> {
        self.paint_boot()?;
        self.paint_live()?;
        loop {
            let msg = next_message(&self.messages, self.model.composer().locked())?;
            let effect = self.model.update(msg.clone());
            self.paint(&msg, &effect)?;
            if execute(effect) == LoopFlow::Stop {
                return Ok(());
            }
        }
    }
}

// endregion: --- Methods

// region:    --- Support

impl<W: Write> LoopHost<W> {
    /// Paint one message: the rows it carries above, the live block below.
    ///
    /// A resize reflows whatever the terminal held at the previous width, so the
    /// frame it shows is not the frame the host drew: the viewport is cleared, the
    /// rows the user last saw are rewritten from its first row, and the fresh frame
    /// lands directly under them. No row of the previous frame survives below the
    /// new one, which is what makes a resize unable to stack.
    ///
    /// The effect is read here for one thing only: a turn this message dispatches
    /// echoes its prompt, so the user row paints before the turn publishes a record
    /// of it. The echo is the drawer's own slice of the frame: the dispatch enters
    /// the item list, and the rows the plan placed around it — the pair above the
    /// block and the rows it closes on — are the rows painted here. No seam
    /// composes a gap of its own, and no neighbour is remembered.
    ///
    /// The echo carries the footer facts the dispatch was accepted with — the pair
    /// the turn request states — while the stamp stays the record's, so the settled
    /// block adds one segment to the footer row already drawn and never a row.
    fn paint(&mut self, msg: &LoopMsg, effect: &Effect) -> Result<(), String> {
        if let Effect::RunTurn(request) = effect {
            let rows = self.dispatch(request)?;
            self.paint_rows(&rows)?;
        }
        match msg {
            LoopMsg::Resize { rows, .. } => self.reflow(*rows)?,
            LoopMsg::Transcript { rows, .. } => self.paint_rows(rows)?,
            // A command's rows paint exactly as a turn's do: it is the answer the user
            // asked for, and the live block follows it. No turn state moved for it, so
            // nothing else about this message is the host's.
            LoopMsg::Command { rows, .. } => self.paint_rows(rows)?,
            LoopMsg::Frame(streamed) => self.paint_rows(&streamed.finished)?,
            // `/new` minted a new session, so the pane the departed one filled is no
            // longer this surface's content: it is cleared and the session's opening
            // banner takes the first row again. The drawer forgets the departed
            // session's items with it, so the new session opens on its own frame.
            LoopMsg::SessionStarted => {
                self.surface.lock_transcript()?.reset();
                self.restart_pane()?
            }
            LoopMsg::TurnFailed { reason, .. } => {
                self.paint_rows(&[format!("[turn: {reason}]")])?
            }
            LoopMsg::CommandUnrun(label) => {
                let row = view_command_unrun(label, self.ink());
                self.paint_rows(&[row])?
            }
            LoopMsg::SwitchApplied(report) => {
                self.adopt_theme(report);
                let rows = view_switch_report(report, self.ink());
                self.paint_rows(&rows)?
            }
            _ => {}
        }
        self.paint_live()
    }

    /// Fold a dispatched prompt into the drawer and answer the rows it paints.
    ///
    /// A prompt the loop dispatches publishes no record of its own, so the loop
    /// hands the drawer the record that would have carried it: the user entry
    /// enters the item list, and the rows painted are the plan's slice below what
    /// the drawer already answered. The record's stamps are the request's — the
    /// pair the submission was accepted with — because the session can run as a
    /// different pair by the time a queued prompt dispatches.
    ///
    /// The fold's idempotence key is its ordinal: a claim at or below the ordinal
    /// the drawer already holds folds nothing. The stamps are never identity — two
    /// prompts accepted under different pairs are two records — and no surface
    /// compares them to decide whether a record is new.
    fn dispatch(&mut self, request: &TurnRequest) -> Result<Vec<String>, String> {
        let record = SessionRecord::Prompt(PromptRecord {
            text: request.prompt.clone(),
            stamps: request.stamps.clone(),
            task_id: None,
        });
        let mut drawer = self.surface.lock_transcript()?;
        drawer.draw(RenderInput::Record(&record));
        Ok(drawer.pending_rows())
    }
}

// endregion: --- Support
