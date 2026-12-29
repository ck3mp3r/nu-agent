//! The picker container's state machine: which kind is open, what the active
//! one holds, and what a key does to it.

use crate::interaction::input::Key;
use crate::state::CommandPaletteAction;
use crate::view::TuiView;

use super::levels::model_level_options;
use super::types::{
    ActivePicker, PickerContainer, PickerEntry, PickerItem, PickerKeyOutcome, PickerOption,
    PickerPayload, PickerRenderKind, PickerState, SubmitAction, SwitchRequest,
};

impl Default for PickerContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl PickerContainer {
    pub fn new() -> Self {
        let entries = vec![
            PickerEntry {
                kind: ActivePicker::CommandPalette,
                state: PickerState::default(),
                edit_query: true,
                submit: SubmitAction::Command(CommandPaletteAction::Help),
            },
            PickerEntry {
                kind: ActivePicker::Model,
                state: PickerState::default(),
                edit_query: true,
                submit: SubmitAction::Switch(SwitchRequest::Model(String::new())),
            },
            PickerEntry {
                kind: ActivePicker::ModelLevel,
                state: PickerState::default(),
                edit_query: true,
                submit: SubmitAction::Switch(SwitchRequest::Model(String::new())),
            },
            PickerEntry {
                kind: ActivePicker::Agent,
                state: PickerState::default(),
                edit_query: true,
                submit: SubmitAction::Switch(SwitchRequest::Agent(String::new())),
            },
            PickerEntry {
                kind: ActivePicker::Session,
                state: PickerState::default(),
                edit_query: true,
                submit: SubmitAction::Switch(SwitchRequest::Session(String::new())),
            },
            PickerEntry {
                kind: ActivePicker::Theme,
                state: PickerState::default(),
                edit_query: false,
                submit: SubmitAction::Switch(SwitchRequest::Theme(String::new())),
            },
            PickerEntry {
                kind: ActivePicker::InlineSlash,
                state: PickerState::default(),
                edit_query: false,
                submit: SubmitAction::SlashAccept,
            },
        ];
        Self::with_entries(entries)
    }

    pub(super) fn index_of(&self, kind: ActivePicker) -> usize {
        match kind {
            ActivePicker::CommandPalette => 0,
            ActivePicker::Model => 1,
            ActivePicker::ModelLevel => 2,
            ActivePicker::Agent => 3,
            ActivePicker::Session => 4,
            ActivePicker::Theme => 5,
            ActivePicker::InlineSlash => 6,
            ActivePicker::None => 0,
        }
    }

    pub(crate) fn open(&mut self, kind: ActivePicker) -> &mut PickerEntry {
        for e in &mut self.entries {
            e.state.open = false;
        }
        let idx = self.index_of(kind);
        self.entries[idx].state.open = true;
        &mut self.entries[idx]
    }

    pub fn close(&mut self) {
        for e in &mut self.entries {
            e.state.close();
        }
    }

    pub fn active(&self) -> Option<ActivePicker> {
        self.entries.iter().find(|e| e.state.open).map(|e| e.kind)
    }

    pub fn render_kind(&self) -> Option<PickerRenderKind> {
        match self.active() {
            Some(ActivePicker::CommandPalette) => Some(PickerRenderKind::CommandPalette),
            Some(ActivePicker::Model) => Some(PickerRenderKind::Model),
            Some(ActivePicker::ModelLevel) => Some(PickerRenderKind::ModelLevel),
            Some(ActivePicker::Agent) => Some(PickerRenderKind::Agent),
            Some(ActivePicker::Session) => Some(PickerRenderKind::Session),
            Some(ActivePicker::Theme) => Some(PickerRenderKind::Theme),
            Some(ActivePicker::InlineSlash) => Some(PickerRenderKind::InlineSlash),
            Some(ActivePicker::None) | None => None,
        }
    }

    pub fn active_state(&self) -> Option<&PickerState<PickerOption>> {
        self.entries.iter().find(|e| e.state.open).map(|e| &e.state)
    }

    pub fn active_state_mut(&mut self) -> Option<&mut PickerState<PickerOption>> {
        self.entries
            .iter_mut()
            .find(|e| e.state.open)
            .map(|e| &mut e.state)
    }

    /// Positions the active picker's selection on the option whose id matches
    /// `id`. No-op when no option matches or no entry is active.
    pub fn position_selection(&mut self, id: &str) {
        let Some(state) = self.active_state_mut() else {
            return;
        };
        if let Some(idx) = state.options.iter().position(|opt| opt.id == id) {
            state.selection = idx;
        }
    }

    pub fn active_entry(&self) -> Option<&PickerEntry> {
        self.entries.iter().find(|e| e.state.open)
    }

    pub fn active_entry_mut(&mut self) -> Option<&mut PickerEntry> {
        self.entries.iter_mut().find(|e| e.state.open)
    }

    pub fn clamp_selections(&mut self) {
        for e in &mut self.entries {
            let len = e.state.filtered().len();
            e.state.clamp_selection(len);
        }
    }

    /// The label of the selected inline-slash option, when the active picker has
    /// one. The accept path submits this text, so the picker owns the lookup.
    pub fn selected_slash_label(&self) -> Option<String> {
        let opt = self.active_state()?.selected()?;
        match &opt.payload {
            PickerPayload::Slash { command, .. } => Some(command.label().to_string()),
            _ => None,
        }
    }

    /// The text accepting the selected inline-slash row fills the input with,
    /// when the row names a plugin command: `/{name} ` — the payload's name and
    /// the space that ends the command token, so the list closes and the user
    /// writes the arguments. The surface owns the refill; the picker only names
    /// the text.
    pub fn selected_plugin_command_refill(&self) -> Option<String> {
        let opt = self.active_state()?.selected()?;
        match &opt.payload {
            PickerPayload::PluginCommand { name, .. } => Some(format!("/{name} ")),
            _ => None,
        }
    }

    pub fn handle_key(
        &mut self,
        key: Key,
        active_model: &agnt_kernel::ActiveModel,
    ) -> PickerKeyOutcome {
        let Some(kind) = self.active() else {
            return PickerKeyOutcome::Pass;
        };
        // The model picker's Enter either opens the level popup or dispatches,
        // and the popup's Esc steps back to it: both need the container, not
        // just the entry.
        match kind {
            ActivePicker::Model => return self.handle_model_key(key, active_model),
            ActivePicker::ModelLevel => return self.handle_level_key(key),
            _ => {}
        }
        let Some(entry) = self.active_entry_mut() else {
            return PickerKeyOutcome::Pass;
        };
        match entry.kind {
            ActivePicker::CommandPalette => match key {
                Key::CtrlC => PickerKeyOutcome::Quit,
                other => Self::query_picker(entry, other, true),
            },
            ActivePicker::Agent | ActivePicker::Session | ActivePicker::Theme => {
                Self::query_picker(entry, key, true)
            }
            ActivePicker::InlineSlash => match key {
                Key::Enter | Key::Tab => Self::accept_slash(entry),
                Key::Esc => {
                    entry.state.close();
                    PickerKeyOutcome::Consumed(true)
                }
                Key::Up | Key::CtrlP | Key::CtrlK => {
                    entry.state.move_up();
                    PickerKeyOutcome::Consumed(true)
                }
                Key::Down | Key::CtrlN | Key::CtrlJ => {
                    entry.state.move_down();
                    PickerKeyOutcome::Consumed(true)
                }
                Key::PageUp | Key::CtrlU => {
                    entry.state.move_page_up();
                    PickerKeyOutcome::Consumed(true)
                }
                Key::PageDown | Key::CtrlD => {
                    entry.state.move_page_down();
                    PickerKeyOutcome::Consumed(true)
                }
                _ => PickerKeyOutcome::Pass,
            },
            ActivePicker::Model | ActivePicker::ModelLevel | ActivePicker::None => {
                PickerKeyOutcome::Pass
            }
        }
    }

    /// The model list's keys.
    ///
    /// One press is the query picker's alone to intercept: Enter on a row that
    /// lists levels opens the level popup instead of dispatching. Every other
    /// press — Enter on a row without levels, Enter with no selection,
    /// navigation, type-ahead, Esc — is the query picker's, whose Enter routes
    /// through [`Self::resolve_submit`]. Tab is the query picker's alone: it
    /// submits the highlighted row's model identity and never opens the level
    /// popup.
    fn handle_model_key(
        &mut self,
        key: Key,
        active_model: &agnt_kernel::ActiveModel,
    ) -> PickerKeyOutcome {
        let levelled = if key == Key::Enter {
            self.entry_mut(ActivePicker::Model)
                .and_then(|entry| entry.state.selected())
                .and_then(|option| match option.payload {
                    PickerPayload::Model {
                        identity, levels, ..
                    } if !levels.is_empty() => Some((identity, levels)),
                    _ => None,
                })
        } else {
            None
        };
        if let Some((identity, levels)) = levelled {
            let options = model_level_options(&identity, &levels);
            let selection = options.level_selection(active_model);
            let entry = self.open(ActivePicker::ModelLevel);
            entry.state.options = options;
            entry.state.query.clear();
            entry.state.selection = selection;
            return PickerKeyOutcome::Consumed(true);
        }
        let Some(entry) = self.entry_mut(ActivePicker::Model) else {
            return PickerKeyOutcome::Pass;
        };
        Self::query_picker(entry, key, true)
    }

    /// The level popup's keys: the query picker's, except that Esc steps back
    /// to the model list, whose selection the open left untouched.
    fn handle_level_key(&mut self, key: Key) -> PickerKeyOutcome {
        if key == Key::Esc {
            self.open(ActivePicker::Model);
            return PickerKeyOutcome::Consumed(true);
        }
        let Some(entry) = self.entry_mut(ActivePicker::ModelLevel) else {
            return PickerKeyOutcome::Pass;
        };
        Self::query_picker(entry, key, true)
    }

    fn entry_mut(&mut self, kind: ActivePicker) -> Option<&mut PickerEntry> {
        self.entries.iter_mut().find(|entry| entry.kind == kind)
    }

    fn query_picker(entry: &mut PickerEntry, key: Key, edit_query: bool) -> PickerKeyOutcome {
        match key {
            Key::Esc => {
                entry.state.close();
                PickerKeyOutcome::Consumed(true)
            }
            Key::Enter | Key::Tab => {
                let Some(resolved) = Self::resolve_submit(entry) else {
                    // No selection: the key dismisses the picker without dispatching
                    // the entry's placeholder submit action.
                    entry.state.close();
                    return PickerKeyOutcome::Consumed(true);
                };
                PickerKeyOutcome::Submit(resolved)
            }
            Key::Up | Key::CtrlP | Key::CtrlK => {
                entry.state.move_up();
                PickerKeyOutcome::Consumed(true)
            }
            Key::Down | Key::CtrlN | Key::CtrlJ => {
                entry.state.move_down();
                PickerKeyOutcome::Consumed(true)
            }
            Key::PageUp | Key::CtrlU => {
                entry.state.move_page_up();
                PickerKeyOutcome::Consumed(true)
            }
            Key::PageDown | Key::CtrlD => {
                entry.state.move_page_down();
                PickerKeyOutcome::Consumed(true)
            }
            Key::Backspace if edit_query => {
                entry.state.backspace_query_char();
                PickerKeyOutcome::Consumed(true)
            }
            Key::Char(ch) if edit_query => {
                entry.state.append_query_char(ch);
                PickerKeyOutcome::Consumed(true)
            }
            _ => PickerKeyOutcome::Consumed(true),
        }
    }

    /// The inline-slash accept: the row UNDER THE CURSOR decides. A row that can
    /// act is submitted; a row that cannot does nothing — the picker stays open,
    /// the selection stays on that row, nothing is queued, and the typed text
    /// stays in the input. The accept never substitutes a neighbour: only the
    /// walk moves the cursor, and it steps over the rows that cannot act. A
    /// plugin command claims no submit at all: the surface refills the input
    /// with the row's label, so the user writes the arguments first.
    fn accept_slash(entry: &PickerEntry) -> PickerKeyOutcome {
        match entry.state.selected() {
            Some(option) if option.selectable() => match &option.payload {
                PickerPayload::PluginCommand { .. } => PickerKeyOutcome::Consumed(true),
                _ => PickerKeyOutcome::Submit(SubmitAction::SlashAccept),
            },
            _ => PickerKeyOutcome::Consumed(true),
        }
    }

    fn resolve_submit(entry: &PickerEntry) -> Option<SubmitAction> {
        let opt = entry.state.selected()?;
        let resolved = match &entry.submit {
            SubmitAction::Switch(SwitchRequest::Model(_)) => match &opt.payload {
                PickerPayload::Model { identity, .. } => {
                    SubmitAction::Switch(SwitchRequest::Model(identity.clone()))
                }
                PickerPayload::ModelLevel { model, level } => {
                    let identity = agnt_kernel::ActiveModel {
                        model: model.clone(),
                        level: level.clone(),
                    }
                    .identity();
                    SubmitAction::Switch(SwitchRequest::Model(identity))
                }
                _ => entry.submit.clone(),
            },
            SubmitAction::Switch(SwitchRequest::Agent(_)) => match &opt.payload {
                PickerPayload::Agent { name, .. } => {
                    SubmitAction::Switch(SwitchRequest::Agent(name.clone()))
                }
                _ => entry.submit.clone(),
            },
            SubmitAction::Switch(SwitchRequest::Session(_)) => match &opt.payload {
                PickerPayload::Session { session_id, .. } => {
                    SubmitAction::Switch(SwitchRequest::Session(session_id.clone()))
                }
                _ => entry.submit.clone(),
            },
            SubmitAction::Switch(SwitchRequest::Theme(_)) => {
                SubmitAction::Switch(SwitchRequest::Theme(opt.id.clone()))
            }
            SubmitAction::Command(_) => match &opt.payload {
                PickerPayload::Command(a) => SubmitAction::Command(*a),
                _ => entry.submit.clone(),
            },
            other => other.clone(),
        };
        Some(resolved)
    }
}

// region:    --- Mouse

use super::types::PickerTableHit;

impl PickerContainer {
    /// The container over its entries, with no table painted yet.
    fn with_entries(entries: Vec<PickerEntry>) -> Self {
        Self {
            entries,
            table_hit: PickerTableHit::default(),
        }
    }

    /// Publish the screen geometry of the picker table the frame just painted,
    /// so the next click can name the row under it. The paint path clears it on
    /// every frame no modal picker draws in.
    pub(crate) fn set_table_hit(&mut self, hit: Option<PickerTableHit>) {
        self.table_hit = hit.unwrap_or_default();
    }

    /// The filtered-option index under the screen cell, when a modal picker's
    /// painted table covers it on a data row. The inline slash list belongs to
    /// the composer and answers no mouse, and no open picker means no hit.
    pub(crate) fn option_at(&self, column: u16, row: u16) -> Option<usize> {
        match self.active() {
            Some(ActivePicker::InlineSlash) | None => None,
            Some(_) => self.table_hit.option_at(column, row),
        }
    }

    /// Move the active picker's selection onto the filtered option `index`, as a
    /// click on its row asks. A row the keyboard may not land on takes no
    /// selection either. Returns whether the selection moved.
    pub(crate) fn select_option(&mut self, index: usize) -> bool {
        let Some(state) = self.active_state_mut() else {
            return false;
        };
        let options = state.filtered();
        if state.selection == index {
            return false;
        }
        if !options.get(index).is_some_and(PickerOption::selectable) {
            return false;
        }
        state.selection = index;
        true
    }
}

// endregion: --- Mouse
