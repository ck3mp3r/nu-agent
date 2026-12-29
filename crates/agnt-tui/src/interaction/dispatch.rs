use agnt_runtime::protocol::event::PermissionDecision;

use crate::{
    interaction::input::Key,
    state::{AppState, InfoPanel, InputMode, PickerKeyOutcome, ScrollAction, SubmitAction},
};

/// What the input-boundary lens does with a key.
///
/// The lens owns the surfaces that sit above the reducer's keymap — an open
/// info panel, an open picker, the permission card, the agent-cycle chord. It
/// reports the outcome instead of rewriting an action, so the reducer applies
/// the behavior against its own state.
pub(crate) enum KeyLens {
    /// The lens handled the key; the payload reports whether state changed.
    Consumed(bool),
    /// The card's scroll keys: the reducer applies this scroll action.
    Scroll(ScrollAction),
    /// The picker resolved a submit action.
    PickerSubmit(SubmitAction),
    /// The card's decision keys resolve a decision the reducer applies.
    Decision(PermissionDecision),
    /// The panel lens resolves Ctrl-C to a quit.
    Quit,
    /// Escape that closes an info panel: the panel lens has closed itself and
    /// the reducer's escape coupling ends the press at the surface. An open
    /// picker never reports this variant — its own `handle_key` closes it and
    /// reports [`KeyLens::Consumed`], so a surface-close press cannot arm or
    /// confirm the abort. A bare press reaches the coupling, which arms or
    /// confirms the cancel, or exits the mode when the turn is idle.
    Escape,
    /// Not the lens's key: the reducer keymap handles it.
    Pass,
}

/// What a key answers to the open quit confirm card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuitConfirmKey {
    /// Confirm the quit.
    Quit,
    /// Dismiss the card without quitting.
    Dismiss,
}

impl QuitConfirmKey {
    /// The key's answer to the quit confirm card, or `None` when the key is not
    /// the card's: any other key disarms it and routes on.
    pub(crate) fn of(key: Key) -> Option<Self> {
        match key {
            Key::Enter | Key::Char('y') => Some(Self::Quit),
            Key::Esc | Key::Char('n') => Some(Self::Dismiss),
            _ => None,
        }
    }
}

impl AppState {
    /// Run the pre-keymap lenses in their fixed order: the quit confirm card,
    /// the info panel, the picker, the permission card, the agent-cycle chord.
    /// Everything else is the reducer's.
    pub(crate) fn rewrite_action(&mut self, key: Key) -> KeyLens {
        // The quit confirm card sits above every other surface: it opens on a
        // bare Ctrl-C, so no panel or picker is up while it shows.
        if self.quit_confirm_popup_open()
            && let Some(answer) = QuitConfirmKey::of(key)
        {
            self.disarm_quit_confirmation();
            if answer == QuitConfirmKey::Quit {
                self.quit_requested = true;
            }
            return KeyLens::Consumed(true);
        }

        if let Some(panel) = self.info_panel {
            return self.rewrite_panel_key(panel, key);
        }

        if self.picker.active().is_some() {
            // Every picker's own Esc closes it and the press ends there: the press
            // never reaches the reducer's escape coupling, so a surface-close press
            // cannot arm or confirm the abort. The reducer repaints when the picker
            // reports a change.
            match self
                .picker
                .handle_key(key, &self.status.identity.active_model)
            {
                PickerKeyOutcome::Consumed(changed) => return KeyLens::Consumed(changed),
                PickerKeyOutcome::Submit(submit) => return KeyLens::PickerSubmit(submit),
                PickerKeyOutcome::Quit => return KeyLens::Quit,
                PickerKeyOutcome::Pass => {}
            }
        }

        // The card owns its decision keys, but not Esc: Esc falls through to the
        // busy-mode escalation and the keymap below, so it exits insert mode or
        // arms the turn-cancel confirmation instead of denying.
        if self.permission.has_prompt() && key != Key::Esc {
            return self.rewrite_card_key(key);
        }

        // Tab cycles agents in insert mode
        if key == Key::Tab && self.input.mode == InputMode::Insert && self.has_agents_to_cycle() {
            self.queue_cycle_agent_request();
            return KeyLens::Consumed(true);
        }

        KeyLens::Pass
    }

    /// The info-panel lens: the panel keeps its own scroll cursor and, for the MCP
    /// and plugin panels, its own query and selection. The frame repaints only while
    /// the dirty flag is set, so a mutation reports whether it changed what the panel
    /// draws — a move that wraps onto the same row changes nothing.
    fn rewrite_panel_key(&mut self, panel: InfoPanel, key: Key) -> KeyLens {
        match panel {
            InfoPanel::Mcps => self.rewrite_mcp_panel_key(key),
            InfoPanel::Plugins => self.rewrite_plugin_panel_key(key),
            InfoPanel::Tools => self.rewrite_tools_panel_key(key),
            _ => self.rewrite_scroll_panel_key(key),
        }
    }

    /// The scroll-panel lens: the panels whose content is one wrapped stack keep a
    /// scroll cursor and nothing else.
    fn rewrite_scroll_panel_key(&mut self, key: Key) -> KeyLens {
        match key {
            Key::Esc => KeyLens::Escape,
            Key::CtrlC => KeyLens::Quit,
            Key::Up | Key::CtrlP | Key::CtrlK => {
                self.info_panel_scroll.scroll_up();
                KeyLens::Consumed(true)
            }
            Key::Down | Key::CtrlN | Key::CtrlJ => {
                self.info_panel_scroll.scroll_down();
                KeyLens::Consumed(true)
            }
            Key::PageUp | Key::CtrlU => {
                self.info_panel_scroll.scroll_page_up();
                KeyLens::Consumed(true)
            }
            Key::PageDown | Key::CtrlD => {
                self.info_panel_scroll.scroll_page_down();
                KeyLens::Consumed(true)
            }
            _ => KeyLens::Consumed(false),
        }
    }

    /// The MCP panel lens: the selection moves over the filtered rows, Enter and
    /// Space toggle the selected server, and every other character filters.
    fn rewrite_mcp_panel_key(&mut self, key: Key) -> KeyLens {
        match key {
            Key::Esc => {
                self.status.mcp.clear_mcp_panel_query();
                KeyLens::Escape
            }
            Key::CtrlC => KeyLens::Quit,
            Key::Up | Key::CtrlP | Key::CtrlK => {
                let before = self.status.mcp.mcp_panel_selection;
                self.status.mcp.mcp_panel_move_up();
                KeyLens::Consumed(self.status.mcp.mcp_panel_selection != before)
            }
            Key::Down | Key::CtrlN | Key::CtrlJ => {
                let before = self.status.mcp.mcp_panel_selection;
                self.status.mcp.mcp_panel_move_down();
                KeyLens::Consumed(self.status.mcp.mcp_panel_selection != before)
            }
            Key::PageUp | Key::CtrlU => {
                let before = self.status.mcp.mcp_panel_selection;
                self.status.mcp.mcp_panel_page_up();
                KeyLens::Consumed(self.status.mcp.mcp_panel_selection != before)
            }
            Key::PageDown | Key::CtrlD => {
                let before = self.status.mcp.mcp_panel_selection;
                self.status.mcp.mcp_panel_page_down();
                KeyLens::Consumed(self.status.mcp.mcp_panel_selection != before)
            }
            Key::Enter | Key::Char(' ') => {
                KeyLens::Consumed(self.status.mcp.queue_selected_mcp_toggle_request())
            }
            // Every other character filters the panel, as it does in the palette and
            // the pickers. Space stays with the toggle.
            Key::Char(ch) => {
                self.status.mcp.append_mcp_panel_query_char(ch);
                KeyLens::Consumed(true)
            }
            Key::Backspace => KeyLens::Consumed(self.status.mcp.backspace_mcp_panel_query_char()),
            _ => KeyLens::Consumed(false),
        }
    }

    /// The plugin panel lens: the selection moves over the filtered rows and every
    /// other character filters. The panel is read-only, so Space filters like every
    /// other character instead of acting on the row.
    fn rewrite_plugin_panel_key(&mut self, key: Key) -> KeyLens {
        match key {
            Key::Esc => {
                self.status.plugin.clear_plugin_panel_query();
                KeyLens::Escape
            }
            Key::CtrlC => KeyLens::Quit,
            Key::Up | Key::CtrlP | Key::CtrlK => {
                let before = self.status.plugin.selection;
                self.status.plugin.plugin_panel_move_up();
                KeyLens::Consumed(self.status.plugin.selection != before)
            }
            Key::Down | Key::CtrlN | Key::CtrlJ => {
                let before = self.status.plugin.selection;
                self.status.plugin.plugin_panel_move_down();
                KeyLens::Consumed(self.status.plugin.selection != before)
            }
            Key::PageUp | Key::CtrlU => {
                let before = self.status.plugin.selection;
                self.status.plugin.plugin_panel_page_up();
                KeyLens::Consumed(self.status.plugin.selection != before)
            }
            Key::PageDown | Key::CtrlD => {
                let before = self.status.plugin.selection;
                self.status.plugin.plugin_panel_page_down();
                KeyLens::Consumed(self.status.plugin.selection != before)
            }
            Key::Char(ch) => {
                self.status.plugin.append_plugin_panel_query_char(ch);
                KeyLens::Consumed(true)
            }
            Key::Backspace => {
                KeyLens::Consumed(self.status.plugin.backspace_plugin_panel_query_char())
            }
            _ => KeyLens::Consumed(false),
        }
    }

    /// The tools panel lens: the selection moves over the filtered rows and every
    /// other character filters. The panel is read-only, so Space filters like every
    /// other character instead of acting on the row.
    fn rewrite_tools_panel_key(&mut self, key: Key) -> KeyLens {
        match key {
            Key::Esc => {
                self.status.tools.clear_query();
                KeyLens::Escape
            }
            Key::CtrlC => KeyLens::Quit,
            Key::Up | Key::CtrlP | Key::CtrlK => {
                let before = self.status.tools.selection;
                self.status.tools.move_up();
                KeyLens::Consumed(self.status.tools.selection != before)
            }
            Key::Down | Key::CtrlN | Key::CtrlJ => {
                let before = self.status.tools.selection;
                self.status.tools.move_down();
                KeyLens::Consumed(self.status.tools.selection != before)
            }
            Key::PageUp | Key::CtrlU => {
                let before = self.status.tools.selection;
                self.status.tools.page_up();
                KeyLens::Consumed(self.status.tools.selection != before)
            }
            Key::PageDown | Key::CtrlD => {
                let before = self.status.tools.selection;
                self.status.tools.page_down();
                KeyLens::Consumed(self.status.tools.selection != before)
            }
            Key::Char(ch) => {
                self.status.tools.append_query_char(ch);
                KeyLens::Consumed(true)
            }
            Key::Backspace => KeyLens::Consumed(self.status.tools.backspace_query_char()),
            _ => KeyLens::Consumed(false),
        }
    }

    /// The permission card's decision and scroll keys. Every other key is consumed
    /// without effect: the card owns the input while it is up, so nothing leaks
    /// into the textarea and no decision fires.
    fn rewrite_card_key(&self, key: Key) -> KeyLens {
        let select = self.input.mode == InputMode::Visual;
        match key {
            Key::Char('a') => KeyLens::Decision(PermissionDecision::AllowOnce),
            Key::Char('A') => KeyLens::Decision(PermissionDecision::AllowAlways),
            Key::Char('d') => KeyLens::Decision(PermissionDecision::Deny),
            // A cancel answers the ask too, with the disposition the TTY loop's
            // gate records for the same key: the kernel's decisions carry no
            // cancel of their own, and a cancel's disposition is the timeout's —
            // deny. The card answers it here, so the two surfaces agree on the
            // key instead of the TUI demanding Esc first.
            Key::CtrlC => KeyLens::Decision(PermissionDecision::Deny),
            Key::Up => KeyLens::Scroll(ScrollAction::LineUp { select }),
            Key::Down => KeyLens::Scroll(ScrollAction::LineDown { select }),
            Key::PageUp | Key::CtrlU => KeyLens::Scroll(ScrollAction::PageUp { select }),
            Key::PageDown | Key::CtrlD => KeyLens::Scroll(ScrollAction::PageDown { select }),
            _ => KeyLens::Consumed(true),
        }
    }
}
