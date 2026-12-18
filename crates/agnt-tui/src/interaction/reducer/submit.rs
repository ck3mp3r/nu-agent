//! The submit lanes: one typed submission, and the picker's accept.

use crate::state::{
    ActivePicker, AppState, Availability, CommandAvailability, PromptFacts, SubmitAction,
    SwitchRequest,
};
use agnt_runtime::protocol::contracts::SharedUiAction;
use agnt_runtime::protocol::slash::{SlashParseResult, extract_session_id, parse_slash_command};

impl AppState {
    pub(super) fn handle_submit(&mut self, submitted_text: String, facts: PromptFacts) -> bool {
        self.input.pending_submit_text = None;
        if submitted_text.trim().is_empty() {
            return false;
        }

        let parsed = parse_slash_command(&submitted_text);
        // A command that cannot run is refused here, before any lane takes it: the
        // reason is the sentence the row carried, so a command the surface offers as
        // unavailable is never a silent no-op. No command is named to gate it — the
        // answer comes from the facts the surface holds.
        if let SlashParseResult::Command(command) = &parsed
            && let Availability::Unavailable(reason) = command.availability(&self.status)
        {
            let reason = reason.to_string();
            self.status.message.set_warning(reason);
            return true;
        }

        match parsed {
            SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Models) => {
                self.queue_launch_request(SharedUiAction::Models);
                return true;
            }
            SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Agent) => {
                self.queue_launch_request(SharedUiAction::Agents);
                return true;
            }
            SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Session) => {
                if let Some(session_id) = extract_session_id(&submitted_text) {
                    self.queue_switch_request(SwitchRequest::Session(session_id.to_string()));
                } else {
                    self.queue_launch_request(SharedUiAction::Sessions);
                }
                return true;
            }
            SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Theme) => {
                self.queue_launch_request(SharedUiAction::Themes);
                return true;
            }
            SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Stats) => {
                self.queue_launch_request(SharedUiAction::RenderStats);
                return true;
            }
            SlashParseResult::Command(_) => {
                self.enqueue_immediate_submission_with_facts(submitted_text, facts);
                return true;
            }
            SlashParseResult::Unknown(_) => {
                // Two lanes, one rule: text whose first token names a plugin command
                // rides the prompt lane, where the stage resolves it into a turn and
                // the transcript carries the user's row. Any other unmatched slash
                // keeps the command lane, where the stage drops it with a warning.
                let names_plugin_command = command_token(&submitted_text)
                    .is_some_and(|token| self.status.plugin.declares_command(token));
                if names_plugin_command {
                    self.enqueue_prompt_with_facts(submitted_text, facts);
                } else {
                    self.enqueue_immediate_submission_with_facts(submitted_text, facts);
                }
                return true;
            }
            SlashParseResult::NotSlash => {}
        }

        self.enqueue_prompt_with_facts(submitted_text, facts);
        true
    }

    pub(super) fn handle_picker_submit(&mut self, submit: SubmitAction) -> bool {
        match submit {
            SubmitAction::Switch(req) => {
                self.queue_switch_request(req);
                self.picker.close();
                true
            }
            SubmitAction::Launch(kind) => {
                let action = match kind {
                    ActivePicker::Model => SharedUiAction::Models,
                    ActivePicker::Agent => SharedUiAction::Agents,
                    ActivePicker::Session => SharedUiAction::Sessions,
                    ActivePicker::Theme => SharedUiAction::Themes,
                    _ => return false,
                };
                self.picker.close();
                self.queue_launch_request(action);
                true
            }
            SubmitAction::Command(action) => {
                if action == crate::state::CommandPaletteAction::Models {
                    self.picker.close();
                    self.queue_launch_request(SharedUiAction::Models);
                    return true;
                }
                if action == crate::state::CommandPaletteAction::Agents {
                    self.picker.close();
                    self.queue_launch_request(SharedUiAction::Agents);
                    return true;
                }
                if action == crate::state::CommandPaletteAction::Sessions {
                    self.picker.close();
                    self.queue_launch_request(SharedUiAction::Sessions);
                    return true;
                }
                if action == crate::state::CommandPaletteAction::Theme {
                    self.picker.close();
                    self.queue_launch_request(SharedUiAction::Themes);
                    return true;
                }
                if let Some(panel) = action.info_panel() {
                    self.open_info_panel(panel);
                } else {
                    self.picker.close();
                }
                true
            }
            SubmitAction::SlashAccept => {
                let Some(selected) = self.picker.selected_slash_label() else {
                    return false;
                };
                self.picker.close();
                let facts = self.submit_facts();
                self.handle_submit(selected, facts)
            }
        }
    }
}

// region:    --- Support

/// The command token a `/` submission names. The rule mirrors the runtime's
/// `resolve_plugin_command`: trim the text, strip the leading `/`, then the
/// token is the text before the first whitespace. The body between the `/` and
/// the token is never trimmed, so `/ team x` names the empty token.
///
/// `None` when the text carries no leading `/`, so a prose submission names no
/// command. The boundary parses the text once; every lane below reads the
/// token, never the sentence around it.
fn command_token(text: &str) -> Option<&str> {
    let body = text.trim().strip_prefix('/')?;
    match body.split_once(char::is_whitespace) {
        Some((token, _)) => Some(token),
        None => Some(body),
    }
}

// endregion: --- Support
