//! The actions the lanes call: the escape coupling, quit, the mode entries, the
//! yank, and the palette toggle — plus the status strings they print.

use std::time::Instant;

use crate::interaction::cancel::CancelController;
use crate::state::{
    ActivePicker, AppState, CommandPaletteAction, InputMode, PickerOption, PickerPayload,
    PickerRenderKind, UiPhase,
};

pub(crate) const ESC_ABORT_CONFIRM_STATUS: &str = "Esc again to cancel";

pub(crate) const ESC_CANCEL_PENDING_STATUS: &str = "Cancelling…";

pub(crate) const ESC_SETTLED_STATUS: &str = "turn already finished — nothing to cancel";

pub(crate) const VISUAL_REQUIRES_TRANSCRIPT_FOCUS_STATUS: &str =
    "Visual mode requires transcript focus (Tab/h/l).";

impl AppState {
    /// The escape coupling: one press does one thing by phase.
    ///
    /// A press that closes an open surface ends at the surface: it never arms,
    /// never confirms, and never touches the mode, the status bar, or the settle
    /// notice. A bare press on a running turn arms the abort, and a bare press
    /// inside the arm's message lifetime executes it. A bare press that finds an
    /// expired arm drops it silently and re-arms — the message reappears and no
    /// cancel fires out of nowhere. Idle keeps the plain behavior: a settled abort
    /// reports the notice that its lost press is owed, otherwise the mode exits.
    pub(super) fn handle_escape(&mut self, cancel_controller: Option<&CancelController>) -> bool {
        if self.info_panel.is_some() {
            self.close_info_panel();
            return true;
        }

        if self.phase == UiPhase::Idle {
            if self.abort.settle_notice {
                self.abort.settle_notice = false;
                self.status.message.set_message(ESC_SETTLED_STATUS);
                return true;
            }
            if self.input.mode == InputMode::Insert {
                self.enter_normal_mode();
                return true;
            }
            if self.input.mode == InputMode::Visual {
                self.scroll.clear_selection();
                self.enter_normal_mode();
                return true;
            }
            return false;
        }

        if self.phase == UiPhase::AbortPending && self.abort.pending {
            if self.abort.arm_live() {
                return self.handle_escape_confirm(cancel_controller);
            }
            let _ = self.sweep_expired_abort(Instant::now());
        }
        // A busy turn's Esc first folds an expanded thinking rail back to its
        // one-liner, one rail per press. The live arm confirmed above, so the collapse
        // never swallows the second press of the cancel gesture; the idle branch
        // returned earlier, so an idle Esc keeps its mode exits.
        if self.transcript.collapse_latest_reasoning() {
            return true;
        }
        if self.request_abort_confirmation() {
            self.status.message.set_message(ESC_ABORT_CONFIRM_STATUS);
            return true;
        }
        false
    }

    fn handle_escape_confirm(&mut self, cancel_controller: Option<&CancelController>) -> bool {
        if self.phase == UiPhase::AbortPending
            && self.abort.pending
            && self.is_active_cycle()
            && self.abort.arm_live()
        {
            if let Some(controller) = cancel_controller {
                controller.request_cancel();
            }
            self.cancel_pending_to_input();
            self.permission.close_prompt();
            self.enter_insert_mode();
            self.status.message.set_message(ESC_CANCEL_PENDING_STATUS);
            return true;
        }
        false
    }

    pub(super) fn handle_quit(&mut self, cancel_controller: Option<&CancelController>) -> bool {
        if self.phase != crate::state::UiPhase::Idle {
            // Busy: cancel the running turn and quit
            if let Some(controller) = cancel_controller {
                controller.request_cancel();
            }
            self.quit_requested = true;
        } else {
            // Idle: ask for the confirmation, in the centered confirm card
            self.arm_quit_confirmation();
        }
        true
    }

    pub(super) fn handle_enter_insert_mode(&mut self) -> bool {
        if self.phase == UiPhase::Idle {
            self.enter_insert_mode();
            return true;
        }
        false
    }

    pub(super) fn handle_enter_visual_mode(&mut self) -> bool {
        if self.phase != UiPhase::Idle {
            return false;
        }
        // Scroll domain: focus guard, selection start, status lines. The input
        // mode transition stays here (input domain).
        let entered = self.scroll.enter_visual_mode(&mut self.status);
        if entered {
            self.input.mode = InputMode::Visual;
        }
        true
    }

    pub(super) fn handle_enter_normal_mode_from_chord(&mut self) -> bool {
        if self.phase == UiPhase::Idle {
            self.enter_normal_mode();
            return true;
        }
        false
    }

    pub(super) fn handle_yank_selection(&mut self) -> bool {
        if self.input.mode != InputMode::Visual {
            return false;
        }
        // Cross-domain: the payload comes from the transcript model (transcript +
        // scroll + theme domains), the clipboard request stays here (input domain).
        if let Some(payload) = self.yank_selection_payload() {
            self.input.set_clipboard_request(payload);
        }
        self.enter_normal_mode();
        true
    }

    /// Stages the mouse selection's text for the clipboard writer (Q3): the release
    /// of a drag copies what it selected, through the same offscreen paint the
    /// keyboard yank reads (Q11).
    ///
    /// The payload is built here, in the fold, so it names the cells the selection
    /// held at release whatever frame paints next; the highlight stays where it is
    /// until the next press or Esc (Q8). Returns whether a request was staged.
    pub(super) fn handle_copy_cell_selection(&mut self) -> bool {
        let Some(payload) = self.cell_selection_text() else {
            return false;
        };
        self.input.set_clipboard_request(payload);
        true
    }

    pub(super) fn handle_toggle_command_palette(&mut self) -> bool {
        if self.picker.render_kind() == Some(PickerRenderKind::CommandPalette) {
            self.picker.close();
        } else {
            self.info_panel = None;
            let entry = self.picker.open(ActivePicker::CommandPalette);
            entry.state.options = CommandPaletteAction::PALETTE_ACTIONS
                .iter()
                .map(|a| PickerOption {
                    id: a.label().to_string(),
                    display: a.label().to_string(),
                    search_text: a.label().to_string(),
                    section: None,
                    sort_key: Vec::new(),
                    payload: PickerPayload::Command(*a),
                })
                .collect();
        }
        true
    }
}
