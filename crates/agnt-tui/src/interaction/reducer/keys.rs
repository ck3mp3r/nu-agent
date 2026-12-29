//! The key lane: the input-boundary lens, the vim keymaps, the shared keys, the
//! mouse gesture arms, and the wheel gates.

use std::time::Instant;

use crate::interaction::cancel::CancelController;
use crate::interaction::dispatch::KeyLens;
use crate::interaction::input::Key;
use crate::state::{
    ActivePicker, AppState, InputMode, PointerCell, Release, ScrollAction, UiPhase,
};
use agnt_runtime::protocol::event::PermissionDecision;

// region:    --- Key arms

impl AppState {
    /// Fold one key: the input-boundary lens runs first (open panel, open picker,
    /// the permission card, the agent chord); what it leaves behind is the vim
    /// keymap, the insert-exit chords, and the pending `gg` key.
    ///
    /// A mouse selection is dismissed by the key that follows it (Q14): Esc ends
    /// the press there and does nothing else, while any other key still performs
    /// its own action. The draft is never touched by the dismissal.
    pub(super) fn reduce_key(
        &mut self,
        key: Key,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        let dismissed = self.dismiss_mouse_selection();
        if dismissed && key == Key::Esc {
            return true;
        }
        dismissed | self.reduce_key_action(key, cancel_controller)
    }

    fn reduce_key_action(
        &mut self,
        key: Key,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        // The input lock drops insert mode's editing keys — the ones the
        // coordinator owns — while a turn runs. Enter is not one of them: a prompt
        // typed during the turn must queue instead of vanishing. The normal and
        // visual keymaps stay reachable, so jk, gg, the paging keys and `i` still
        // work under a running turn. A modal picker edits its own query, so the gate
        // leaves its keys to the picker; the inline slash list belongs to the
        // composer, so the gate keeps dropping its keys. The card's own keys stay
        // reachable too, so a decision can be taken while the input is locked.
        let locked = self.input_locked && !self.permission.has_prompt();
        let modal_picker_open = self.picker.active().is_some()
            && self.picker.active() != Some(ActivePicker::InlineSlash);
        if locked && self.input.mode == InputMode::Insert && !modal_picker_open && edits_input(key)
        {
            return false;
        }

        match self.rewrite_action(key) {
            KeyLens::Consumed(changed) => changed,
            KeyLens::Scroll(action) => self.scroll.reduce_scroll_action(action),
            KeyLens::PickerSubmit(submit) => self.handle_picker_submit(submit),
            KeyLens::Decision(decision) => self.reduce_permission_decided(decision),
            KeyLens::Quit => self.handle_quit(cancel_controller),
            KeyLens::Escape => self.handle_escape(cancel_controller),
            KeyLens::Pass => self.reduce_keymap(key, cancel_controller),
        }
    }

    pub(super) fn reduce_permission_decided(&mut self, decision: PermissionDecision) -> bool {
        if self.permission.submit_decision(decision) {
            self.ensure_invariants();
        }
        true
    }
}

/// The keys the input lock drops: every key that edits the draft without
/// queueing it. Enter is absent on purpose — it submits, so a prompt typed
/// during a turn reaches the queue.
fn edits_input(key: Key) -> bool {
    matches!(
        key,
        Key::Char(_) | Key::AltEnter | Key::ShiftEnter | Key::Backspace | Key::Delete
    )
}

impl AppState {
    fn reduce_keymap(&mut self, key: Key, cancel_controller: Option<&CancelController>) -> bool {
        // The rail toggle is a surface gesture, not a mode key: `Ctrl-t` reaches the
        // same thinking element from insert, normal, and visual mode, and no bare
        // letter is bound to it — a bare `t` still types.
        if key == Key::CtrlT {
            return self.transcript.toggle_current_reasoning();
        }
        let idle = self.phase == UiPhase::Idle;
        match self.input.mode {
            InputMode::Insert => self.reduce_insert_key(key, idle, cancel_controller),
            InputMode::Normal => self.reduce_normal_key(key, idle, cancel_controller),
            InputMode::Visual => self.reduce_visual_key(key, idle, cancel_controller),
        }
    }

    /// Insert mode: j/k exit chords (the second key within the window leaves insert
    /// mode), Esc leaves insert mode, everything else falls through.
    fn reduce_insert_key(
        &mut self,
        key: Key,
        idle: bool,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        match key {
            Key::Esc => self.reduce_insert_escape(idle, cancel_controller),
            Key::Char('j') | Key::Char('k') => self.reduce_insert_chord(key, idle),
            other => {
                self.input.clear_insert_exit_pending_j();
                self.input.clear_normal_pending_key();
                self.reduce_common_key(other, cancel_controller)
            }
        }
    }

    fn reduce_insert_escape(
        &mut self,
        idle: bool,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        self.input.clear_insert_exit_pending_j();
        self.input.clear_normal_pending_key();
        if idle {
            return self.handle_escape(cancel_controller);
        }
        // Busy: Esc drops to normal mode first — itself a repaint — then the escape
        // coupling arms the cancel confirmation.
        self.enter_normal_mode();
        let _ = self.handle_escape(cancel_controller);
        true
    }

    /// The insert-exit chord. Arming it is an input-state change, so a busy turn
    /// repaints; while idle the armed key reports no change, exactly as the lens
    /// did.
    fn reduce_insert_chord(&mut self, key: Key, idle: bool) -> bool {
        let Key::Char(ch) = key else {
            return false;
        };
        if self.input.insert_exit_pending_j() {
            self.input.clear_insert_exit_pending_j();
            if idle {
                return self.handle_enter_normal_mode_from_chord();
            }
            self.enter_normal_mode();
            return true;
        }
        if ch == 'j' {
            self.input.set_insert_exit_pending_j();
        } else {
            self.input.clear_insert_exit_pending_j();
        }
        !idle
    }

    /// Normal mode: the vim navigation keymap, the pending `gg` key, and the mode
    /// transitions. While busy the keymap still applies, but `i` re-enters insert
    /// mode directly instead of through the idle gate.
    fn reduce_normal_key(
        &mut self,
        key: Key,
        idle: bool,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        self.input.clear_insert_exit_pending_j();
        let select = false;
        match key {
            Key::Esc => {
                self.input.clear_normal_pending_key();
                self.handle_escape(cancel_controller)
            }
            Key::Char('i') => {
                self.input.clear_normal_pending_key();
                if idle {
                    self.handle_enter_insert_mode()
                } else {
                    self.enter_insert_mode();
                    true
                }
            }
            Key::Char('v') => {
                self.input.clear_normal_pending_key();
                self.handle_enter_visual_mode()
            }
            Key::Char('j') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::LineDown { select })
            }
            Key::Char('k') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::LineUp { select })
            }
            Key::Char('h') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::FocusPaneLeft)
            }
            Key::Char('l') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::FocusPaneRight)
            }
            Key::Tab => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::FocusPaneRight)
            }
            Key::BackTab => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::FocusPaneLeft)
            }
            Key::Char('g') => self.reduce_pending_g(),
            Key::Char('G') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::ToBottom { select })
            }
            Key::PageUp | Key::CtrlU => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::PageUp { select })
            }
            Key::PageDown | Key::CtrlD => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::PageDown { select })
            }
            Key::Char(_) | Key::AltEnter | Key::ShiftEnter => {
                self.input.clear_normal_pending_key();
                false
            }
            other => {
                self.input.clear_normal_pending_key();
                self.reduce_common_key(other, cancel_controller)
            }
        }
    }

    /// Visual mode selects as it moves. While idle it owns a closed keymap — a key
    /// it does not name does nothing; while busy the keys pass through to the
    /// common arm, exactly as the lens did.
    fn reduce_visual_key(
        &mut self,
        key: Key,
        idle: bool,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        if !idle {
            self.input.clear_insert_exit_pending_j();
            self.input.clear_normal_pending_key();
            return self.reduce_common_key(key, cancel_controller);
        }
        let select = true;
        match key {
            Key::CtrlP => {
                self.input.clear_normal_pending_key();
                self.handle_toggle_command_palette()
            }
            Key::Char('j') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::LineDown { select })
            }
            Key::Char('k') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::LineUp { select })
            }
            Key::Char('g') => self.reduce_pending_g(),
            Key::Char('G') => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::ToBottom { select })
            }
            Key::Char('y') => {
                self.input.clear_normal_pending_key();
                self.handle_yank_selection()
            }
            Key::Esc => {
                self.input.clear_normal_pending_key();
                self.handle_escape(cancel_controller)
            }
            Key::PageUp | Key::CtrlU => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::PageUp { select })
            }
            Key::PageDown | Key::CtrlD => {
                self.input.clear_normal_pending_key();
                self.scroll
                    .reduce_scroll_action(ScrollAction::PageDown { select })
            }
            _ => {
                self.input.clear_normal_pending_key();
                false
            }
        }
    }

    /// The pending `gg` key: the first `g` arms it, the second one jumps to the top
    /// of the transcript.
    fn reduce_pending_g(&mut self) -> bool {
        let select = self.input.mode == InputMode::Visual;
        if self.input.take_normal_pending_key_if('g') {
            self.scroll
                .reduce_scroll_action(ScrollAction::ToTop { select })
        } else {
            self.input.arm_normal_pending_key('g');
            false
        }
    }

    /// The keys every mode shares: submit, quit, the palette, escape, and paging.
    fn reduce_common_key(
        &mut self,
        key: Key,
        cancel_controller: Option<&CancelController>,
    ) -> bool {
        let select = self.input.mode == InputMode::Visual;
        match key {
            Key::Enter => {
                let text = self.input.pending_submit_text.take().unwrap_or_default();
                // The live submit boundary: the facts are stamped as the prompt is
                // accepted, and they travel with it to the row.
                let facts = self.submit_facts();
                self.handle_submit(text, facts)
            }
            Key::CtrlC => self.handle_quit(cancel_controller),
            Key::CtrlP => self.handle_toggle_command_palette(),
            Key::Esc => self.handle_escape(cancel_controller),
            Key::PageUp | Key::CtrlU => self
                .scroll
                .reduce_scroll_action(ScrollAction::PageUp { select }),
            Key::PageDown | Key::CtrlD => self
                .scroll
                .reduce_scroll_action(ScrollAction::PageDown { select }),
            // Editing keys are the coordinator's TextArea; at the reducer boundary
            // they are no-ops. History and query cycling are coordinator-side too.
            _ => false,
        }
    }

    /// The modal surfaces a mouse gesture yields to: an open info panel, a modal
    /// picker (the inline slash list belongs to the composer and passes through),
    /// a permission card, and a busy turn. They are the click's gates, and a
    /// gesture the gates drop changes nothing at all — not the scroll, not the
    /// draft, not the mode.
    fn gesture_gated(&self) -> bool {
        self.info_panel.is_some()
            || (self.picker.active().is_some()
                && self.picker.active() != Some(ActivePicker::InlineSlash))
            || self.permission.has_prompt()
            || self.phase != UiPhase::Idle
    }

    /// The left button goes down at a frame cell: the press anchors a provisional
    /// selection over the unit its press count matched — the cell for one press,
    /// the word or blank run for two, the row for three (Q1, Q12) — or extends the
    /// one already anchored when Shift is held (Q21).
    ///
    /// A press that continues a click streak folds back the rail toggle the streak's
    /// first click made, so a multi-click selects a word or a row and leaves the rail
    /// as it found it (Q23). Folding it back re-measures the plan, so the anchor is
    /// taken on the hit the retracted layout answers.
    ///
    /// A press clears the keyboard's row selection (Q6) and never changes the input
    /// mode (Q2), so a composer stays a composer.
    pub(super) fn reduce_mouse_press(&mut self, column: u16, row: u16, shift: bool) -> bool {
        // A left press on a modal picker's data row moves the selection onto the
        // option that row paints: the table's own painted geometry names it.
        if let Some(index) = self.picker.option_at(column, row) {
            return self.picker.select_option(index);
        }
        if self.gesture_gated() {
            return false;
        }
        let Some(hit) = self.scroll.hit_test(&self.transcript, column, row) else {
            return false;
        };
        let unit = self
            .mouse
            .press(&hit, Instant::now(), PointerCell { column, row });
        let retracted = match self.mouse.take_rail_retraction() {
            Some(entry) => {
                self.transcript.toggle_reasoning_at(entry);
                true
            }
            None => false,
        };
        let hit = if retracted {
            self.scroll
                .hit_test(&self.transcript, column, row)
                .unwrap_or(hit)
        } else {
            hit
        };
        let dismissed = self.scroll.selection.take().is_some();
        self.scroll.press_cell_at(&hit, unit, shift) || dismissed || retracted
    }

    /// The pointer moves with the left button held: the selection extends to the
    /// cells of the unit the press matched (Q13). A pointer outside the pane extends
    /// nothing and only records where it rests, for the autoscroll to carry it
    /// (Q15, Q17).
    pub(super) fn reduce_mouse_drag(&mut self, column: u16, row: u16) -> bool {
        if self.gesture_gated() {
            return false;
        }
        let pointer = PointerCell { column, row };
        let hit = self.scroll.hit_test(&self.transcript, column, row);
        let Some(unit) = self.mouse.drag(pointer, hit.as_ref()) else {
            return false;
        };
        let Some(hit) = hit else {
            return false;
        };
        self.scroll.drag_cell_at(&hit, unit)
    }

    /// The left button comes up. A single press released on its own cell without
    /// motion is a click: a thinking row toggles its rail (Q10) and any other row
    /// clears the selection. Every other release — after motion (Q1), or the release
    /// of a stationary multi-click (Q23) — keeps the unit selection the gesture
    /// built and copies its cells to the clipboard (Q3).
    pub(super) fn reduce_mouse_release(&mut self, column: u16, row: u16) -> bool {
        let hit = self.scroll.hit_test(&self.transcript, column, row);
        let Some(release) = self.mouse.release(hit.as_ref()) else {
            return false;
        };
        if self.gesture_gated() {
            return false;
        }
        match release {
            Release::Selection { unit } => {
                let moved = match hit {
                    Some(hit) => self.scroll.drag_cell_at(&hit, unit),
                    None => false,
                };
                let copied = self.handle_copy_cell_selection();
                moved || copied
            }
            Release::Click { entry } => {
                let toggled = self.transcript.toggle_reasoning_at(entry);
                if toggled {
                    self.mouse.note_rail_toggle(entry);
                }
                let cleared = self.scroll.clear_cell_selection();
                toggled || cleared
            }
        }
    }

    /// A wheel notch goes through the same modal gates as a key: an open info
    /// panel or picker owns the notch (the inline slash list passes it through), and
    /// the permission card swallows it. The gates report a repaint exactly as the
    /// lens tuples did.
    pub(super) fn reduce_wheel_event(&mut self, up: bool, column: u16, row: u16) -> bool {
        if self.info_panel.is_some() {
            return false;
        }
        if self.picker.active().is_some() && self.picker.active() != Some(ActivePicker::InlineSlash)
        {
            return true;
        }
        if self.permission.has_prompt() {
            return true;
        }
        self.reduce_wheel(up, column, row)
    }

    /// A wheel notch over the transcript scrolls three lines. The notch is a
    /// transient gesture: it leaves the input mode and the pane focus alone, so a
    /// composer stays a composer.
    fn reduce_wheel(&mut self, up: bool, column: u16, row: u16) -> bool {
        let select = self.input.mode == InputMode::Visual;
        if !self.scroll.contains_transcript_point(column, row) {
            return false;
        }
        let action = if up {
            ScrollAction::WheelUp { select }
        } else {
            ScrollAction::WheelDown { select }
        };
        self.scroll.reduce_scroll_action(action)
    }
}

// endregion: --- Key arms
