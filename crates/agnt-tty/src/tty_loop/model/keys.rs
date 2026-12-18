//! The key arms: which surface one key reaches, and the Ctrl-C guard that runs
//! before them all.
//!
//! One press does one thing. A key that is not Ctrl-C clears the quit
//! confirmation before it reaches the surface that owns it, so the hint the arm
//! drew leaves on the next paint, and Ctrl-C runs the guard's chain instead: the
//! gate answers it, then an open panel closes, then a selector, then an armed
//! confirmation, then the draft, and only a press nothing else claims arms.
//!
//! `Esc` is the chain the prompt line owns: the rails it opened fold first, and the
//! press behind them is the cancel gesture's — the arm, its confirmation, and the
//! notice a lost arm leaves.
//!
//! The arms enter the model's own transitions — submit, choose, settle, the
//! palette's sync — so those are visible to this module, and `key` and `paste`
//! are visible back to the module `update` lives in.

use std::time::Instant;

use agnt_kernel::PermissionDecision;

use crate::tty_loop::effect::Effect;
use crate::tty_loop::msg::LoopKey;
use crate::tty_loop::selector::SelectorKind;
use crate::tty_loop::status::StatusNote;

use super::LoopModel;

// region:    --- Methods

impl LoopModel {
    /// Whether a first Ctrl-C is waiting for its confirming press: armed, and
    /// still inside the window it was armed for.
    pub(crate) fn quit_confirmation_armed(&self) -> bool {
        self.quit_confirm_since
            .is_some_and(|since| since.elapsed() < self.quit_confirm_window)
    }

    /// Whether a first `Esc` is waiting for its confirming press.
    ///
    /// The arm is the message it drew, so it ends exactly when that message does: a
    /// press that finds the message expired finds no arm, sweeps it, and arms again.
    pub(crate) fn cancel_armed(&self) -> bool {
        matches!(self.message(), Some(StatusNote::CancelArmed))
    }

    /// Route one key to the surface that owns the keyboard.
    ///
    /// Ctrl-C is answered by the loop itself, and every other key is a key the
    /// quit confirmation does not survive: the arm is cleared before the key
    /// reaches the surface it belongs to, so the hint it drew leaves on the next
    /// paint.
    pub(super) fn key(&mut self, key: LoopKey) -> Effect {
        if key == LoopKey::CtrlC {
            return self.ctrl_c();
        }
        self.disarm_quit_confirmation();
        if self.gate.is_some() {
            return self.gate_key(key);
        }
        if self.panel.is_some() {
            return self.panel_key(key);
        }
        if self.selector.is_some() {
            return self.selector_key(key);
        }
        self.composer_key(key)
    }

    /// A pasted block: text for whichever surface is taking text.
    ///
    /// The palette's query is the draft itself, so pasted text lands in the
    /// composer there; an open panel takes it into its filter, where the panel is one
    /// of the two interactive tables; every other picker owns its own query. A turn
    /// that owns the line takes no paste — the characters a locked turn takes are the
    /// ones the user types — so a bracketed block is dropped while the input is locked.
    pub(super) fn paste(&mut self, text: &str) -> Effect {
        self.disarm_quit_confirmation();
        if self.gate.is_some() {
            return Effect::None;
        }
        if let Some(panel) = &mut self.panel {
            panel.push_filter(text);
            return Effect::None;
        }
        if let Some(selector) = &mut self.selector
            && selector.kind() != SelectorKind::Palette
        {
            selector.push_query(text);
            return Effect::None;
        }
        if self.composer.locked() {
            return Effect::None;
        }
        self.composer.insert_text(text);
        self.sync_palette();
        Effect::None
    }

    /// The global Ctrl-C guard: one press does one thing.
    ///
    /// The order is the TUI chain's, read against the surfaces this loop has: an
    /// open gate owns the key, then an open panel, then the open selector, then an
    /// armed quit confirmation, then the draft. A panel or a picker closes on the
    /// press without arming: a surface the user opened is closed by the key that closes
    /// every surface. Only a press no surface claims and an empty line arms, and the arm
    /// is what the confirming press reads.
    fn ctrl_c(&mut self) -> Effect {
        if self.gate.is_some() {
            return self.gate_key(LoopKey::CtrlC);
        }
        if self.panel.is_some() {
            self.panel = None;
            return Effect::None;
        }
        if self.selector.is_some() {
            return self.selector_key(LoopKey::CtrlC);
        }
        if self.quit_confirmation_armed() {
            self.disarm_quit_confirmation();
            return Effect::Quit;
        }
        if !self.composer.draft().is_empty() {
            self.composer.clear();
            return Effect::None;
        }
        self.arm_quit_confirmation();
        Effect::None
    }

    /// Arm the quit confirmation: the press a second Ctrl-C answers with the
    /// session's end.
    fn arm_quit_confirmation(&mut self) {
        self.quit_confirm_since = Some(Instant::now());
    }

    /// Disarm the quit confirmation, answering whether the arm was still live.
    ///
    /// The hint row is derived from the arm's instant, so clearing the arm clears
    /// the hint on the next paint; an arm that expired on its own changed no row,
    /// and that is what the answer distinguishes. This host repaints the live
    /// block on every message, so no caller routes on it.
    fn disarm_quit_confirmation(&mut self) -> bool {
        let was_armed = self.quit_confirmation_armed();
        self.quit_confirm_since = None;
        was_armed
    }

    /// The gate's decision keys, and the collapse every other key leaves alone.
    fn gate_key(&mut self, key: LoopKey) -> Effect {
        match key {
            LoopKey::Char('a') => self.settle_gate(PermissionDecision::AllowOnce),
            LoopKey::Char('A') => self.settle_gate(PermissionDecision::AllowAlways),
            LoopKey::Char('d') => self.settle_gate(PermissionDecision::Deny),
            // A cancel answers the ask too: the kernel's decisions carry no cancel
            // of their own, and a cancel's disposition is the timeout's — deny —
            // so the record names the refusal instead of leaving the block up.
            LoopKey::CtrlC => self.settle_gate(PermissionDecision::Deny),
            // The bus's own terminal record already resolved the ask on a
            // timeout; the loop only collapses the block it drew.
            LoopKey::Esc => {
                self.gate = None;
                Effect::None
            }
            _ => Effect::None,
        }
    }

    /// The selector's navigation, filter, and choose arms.
    ///
    /// The palette's filter is the draft, so its text keys edit the composer and
    /// the palette follows; every other picker owns its query and the composer is
    /// left alone.
    fn selector_key(&mut self, key: LoopKey) -> Effect {
        match key {
            LoopKey::Up | LoopKey::CtrlP | LoopKey::BackTab => {
                if let Some(selector) = &mut self.selector {
                    selector.move_up();
                }
                Effect::None
            }
            LoopKey::Down | LoopKey::CtrlN => {
                if let Some(selector) = &mut self.selector {
                    selector.move_down();
                }
                Effect::None
            }
            LoopKey::Char(ch) => {
                if self.palette_open() {
                    self.composer.insert_char(ch);
                    self.sync_palette();
                } else if let Some(selector) = &mut self.selector {
                    selector.push_query(&ch.to_string());
                }
                Effect::None
            }
            LoopKey::Backspace => {
                if self.palette_open() {
                    self.composer.backspace();
                    self.sync_palette();
                } else if let Some(selector) = &mut self.selector {
                    selector.pop_query_char();
                }
                Effect::None
            }
            LoopKey::Enter | LoopKey::Tab => self.choose(),
            // `Esc` steps back to the pool this one was opened from, keeping the row
            // it was opened on; a picker opened from the line itself closes.
            LoopKey::Esc => self.step_back(),
            LoopKey::CtrlC => {
                self.close_selector();
                Effect::None
            }
            _ => Effect::None,
        }
    }

    /// The prompt line: the submit and newline keys, then the editing arms.
    ///
    /// Editing stays reachable while a turn runs, and that is what makes the
    /// queue real: a prompt composed during a turn must reach the next turn
    /// instead of vanishing. Only the submit key changes meaning — it queues
    /// while a turn owns the line, and runs the turn otherwise.
    ///
    /// Alt-Enter and Shift-Enter are the input's own newline keys: they edit the
    /// draft and submit nothing.
    ///
    /// Ctrl-C never reaches here: the loop answers it before any surface does.
    fn composer_key(&mut self, key: LoopKey) -> Effect {
        match key {
            LoopKey::Enter => self.submit(),
            LoopKey::AltEnter | LoopKey::ShiftEnter => {
                self.composer.insert_char('\n');
                Effect::None
            }
            LoopKey::Char(ch) => {
                self.composer.insert_char(ch);
                self.sync_palette();
                Effect::None
            }
            LoopKey::Backspace => {
                self.composer.backspace();
                self.sync_palette();
                Effect::None
            }
            LoopKey::Delete | LoopKey::CtrlD => {
                self.composer.delete_forward();
                Effect::None
            }
            LoopKey::Left => {
                self.composer.move_left();
                Effect::None
            }
            LoopKey::Right => {
                self.composer.move_right();
                Effect::None
            }
            LoopKey::Home => {
                self.composer.move_home();
                Effect::None
            }
            LoopKey::End => {
                self.composer.move_end();
                Effect::None
            }
            LoopKey::CtrlU => {
                self.composer.kill_to_start();
                self.sync_palette();
                Effect::None
            }
            LoopKey::CtrlK => {
                self.composer.kill_to_end();
                Effect::None
            }
            LoopKey::Up => {
                self.composer.history_up();
                self.sync_palette();
                Effect::None
            }
            LoopKey::Down | LoopKey::CtrlN => {
                self.composer.history_down();
                self.sync_palette();
                Effect::None
            }
            // The launcher is the prompt line's key, as the TUI's `Ctrl-P` is the reducer's:
            // an open surface owns the press first, so nothing is open here.
            LoopKey::CtrlP => {
                self.open_launcher();
                Effect::None
            }
            // The rail toggle is the prompt line's key: it is answered here, beside
            // the editing keys, because a turn that owns the line is exactly when a
            // thinking element is painted above it. A bare `t` is the `Char` arm's
            // and never reaches this one.
            LoopKey::CtrlT => self.toggle_rail(),
            LoopKey::Esc => self.escape(),
            _ => Effect::None,
        }
    }

    /// The Esc chain of the prompt line.
    ///
    /// A rail the user opened folds back to its one-liner first — one rail per
    /// press, most recent first — because the rail is the smaller thing the key
    /// could mean. Only a press that finds no open rail in the live tail reaches the
    /// line's own Esc, and which Esc that is depends on whether a turn owns the line:
    /// a running turn's press arms the cancel or confirms the arm, and an idle
    /// line's press clears the draft — except on the press an armed cancel was taken
    /// from, which is owed the notice that nothing was left to cancel.
    fn escape(&mut self) -> Effect {
        if self.fold_latest_rail() {
            return Effect::None;
        }
        if self.composer.locked() {
            return self.escape_busy();
        }
        if self.settle_notice {
            self.settle_notice = false;
            self.write_note(StatusNote::TurnFinished);
            return Effect::None;
        }
        self.composer.clear();
        Effect::None
    }

    /// The running turn's Esc: a live arm confirms the cancel, and every other press
    /// arms.
    ///
    /// An arm whose message expired is swept by the same assignment that arms again:
    /// the note reappears with a fresh window, and no cancel fires out of a press
    /// nobody confirmed.
    fn escape_busy(&mut self) -> Effect {
        if self.cancel_armed() {
            return self.cancel_turn();
        }
        self.settle_notice = false;
        self.write_note(StatusNote::CancelArmed);
        Effect::None
    }
}

// endregion: --- Methods
