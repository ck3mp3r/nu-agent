//! The submit lanes: one typed submission, and the picker's accept.

use crate::state::{
    ActivePicker, AppState, Availability, CommandAvailability, PromptFacts, SubmitAction,
    SwitchRequest,
};
use agnt_runtime::protocol::contracts::SharedUiAction;
use agnt_runtime::protocol::slash::{SlashParseResult, extract_session_id, parse_slash_command};

pub(super) fn handle_submit(
    state: &mut AppState,
    submitted_text: String,
    facts: PromptFacts,
) -> bool {
    state.input.pending_submit_text = None;
    if submitted_text.trim().is_empty() {
        return false;
    }

    let parsed = parse_slash_command(&submitted_text);
    // A command that cannot run is refused here, before any lane takes it: the
    // reason is the sentence the row carried, so a command the surface offers as
    // unavailable is never a silent no-op. No command is named to gate it — the
    // answer comes from the facts the surface holds.
    if let SlashParseResult::Command(command) = &parsed
        && let Availability::Unavailable(reason) = command.availability(&state.status)
    {
        let reason = reason.to_string();
        state.status.message.set_warning(reason);
        return true;
    }

    match parsed {
        SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Models) => {
            state.queue_launch_request(SharedUiAction::Models);
            return true;
        }
        SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Agent) => {
            state.queue_launch_request(SharedUiAction::Agents);
            return true;
        }
        SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Session) => {
            if let Some(session_id) = extract_session_id(&submitted_text) {
                state.queue_switch_request(SwitchRequest::Session(session_id.to_string()));
            } else {
                state.queue_launch_request(SharedUiAction::Sessions);
            }
            return true;
        }
        SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Theme) => {
            state.queue_launch_request(SharedUiAction::Themes);
            return true;
        }
        SlashParseResult::Command(agnt_runtime::protocol::slash::SlashCommand::Stats) => {
            state.queue_launch_request(SharedUiAction::RenderStats);
            return true;
        }
        SlashParseResult::Command(_) => {
            state.enqueue_immediate_submission_with_facts(submitted_text, facts);
            return true;
        }
        SlashParseResult::Unknown(_) => {
            // Two lanes, one rule: text whose first token names a plugin command
            // rides the prompt lane, where the stage resolves it into a turn and
            // the transcript carries the user's row. Any other unmatched slash
            // keeps the command lane, where the stage drops it with a warning.
            let names_plugin_command = command_token(&submitted_text)
                .is_some_and(|token| state.status.plugin.declares_command(token));
            if names_plugin_command {
                state.enqueue_prompt_with_facts(submitted_text, facts);
            } else {
                state.enqueue_immediate_submission_with_facts(submitted_text, facts);
            }
            return true;
        }
        SlashParseResult::NotSlash => {}
    }

    state.enqueue_prompt_with_facts(submitted_text, facts);
    true
}

pub(super) fn handle_picker_submit(state: &mut AppState, submit: SubmitAction) -> bool {
    match submit {
        SubmitAction::Switch(req) => {
            state.queue_switch_request(req);
            state.picker.close();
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
            state.picker.close();
            state.queue_launch_request(action);
            true
        }
        SubmitAction::Command(action) => {
            if action == crate::state::CommandPaletteAction::Models {
                state.picker.close();
                state.queue_launch_request(SharedUiAction::Models);
                return true;
            }
            if action == crate::state::CommandPaletteAction::Agents {
                state.picker.close();
                state.queue_launch_request(SharedUiAction::Agents);
                return true;
            }
            if action == crate::state::CommandPaletteAction::Sessions {
                state.picker.close();
                state.queue_launch_request(SharedUiAction::Sessions);
                return true;
            }
            if action == crate::state::CommandPaletteAction::Theme {
                state.picker.close();
                state.queue_launch_request(SharedUiAction::Themes);
                return true;
            }
            if let Some(panel) = action.info_panel() {
                state.open_info_panel(panel);
            } else {
                state.picker.close();
            }
            true
        }
        SubmitAction::SlashAccept => {
            let Some(selected) = state.picker.selected_slash_label() else {
                return false;
            };
            state.picker.close();
            let facts = state.submit_facts();
            handle_submit(state, selected, facts)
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
