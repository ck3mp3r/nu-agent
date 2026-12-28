use std::collections::BTreeMap;

use agnt_kernel::plugin::{PluginCommand, PluginCommandSummary};

use super::fuzzy::fuzzy_matches;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashCommand {
    Compact,
    Uncompact,
    Mcp,
    Help,
    Stats,
    Status,
    Models,
    Agent,
    New,
    Session,
    Theme,
    Skills,
    Plugins,
    Tools,
}

impl SlashCommand {
    pub fn label(&self) -> &'static str {
        match self {
            SlashCommand::Compact => "/compact",
            SlashCommand::Uncompact => "/uncompact",
            SlashCommand::Mcp => "/mcp",
            SlashCommand::Help => "/help",
            SlashCommand::Stats => "/stats",
            SlashCommand::Status => "/status",
            SlashCommand::Models => "/models",
            SlashCommand::Agent => "/agent",
            SlashCommand::New => "/new",
            SlashCommand::Session => "/session",
            SlashCommand::Theme => "/theme",
            SlashCommand::Skills => "/skills",
            SlashCommand::Plugins => "/plugins",
            SlashCommand::Tools => "/tools",
        }
    }

    pub fn summary(&self) -> &'static str {
        match self {
            SlashCommand::Compact => "Force compaction now",
            SlashCommand::Uncompact => "Undo the newest compaction",
            SlashCommand::Mcp => "Enable or disable MCP servers",
            SlashCommand::Help => "View key help",
            SlashCommand::Stats => "Toggle the render-stats popup",
            SlashCommand::Status => "View runtime status",
            SlashCommand::Models => "Switch the active model",
            SlashCommand::Agent => "Switch agent persona",
            SlashCommand::New => "Start a new session",
            SlashCommand::Session => "Switch to an existing session",
            SlashCommand::Theme => "Switch color theme",
            SlashCommand::Skills => "List available skills",
            SlashCommand::Plugins => "List loaded and skipped plugins",
            SlashCommand::Tools => "Show the active persona's tools and permissions",
        }
    }
}

/// Extract the session ID argument from a `/session <id>` input.
/// Returns `None` if the input is just `/session` with no argument.
/// Case-insensitive on the `/session` prefix.
pub fn extract_session_id(input: &str) -> Option<&str> {
    let trimmed = input.trim();
    let rest = trimmed
        .strip_prefix("/session")
        .or_else(|| trimmed.strip_prefix("/Session"))
        .or_else(|| trimmed.strip_prefix("/SESSION"))?
        .trim();
    if rest.is_empty() { None } else { Some(rest) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlashParseResult {
    Command(SlashCommand),
    NotSlash,
    Unknown(String),
}

/// A registered command a submission named, with the text after its label.
///
/// The registry keys a command by the exact name it declared, so the lookup the
/// stage performs normalizes nothing: matching case-insensitively is a surface's
/// concern, and the stage resolves what the registry holds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResolvedCommand {
    /// The command the submission named.
    pub command: PluginCommand,
    /// The text after the command's label, trimmed. Empty for a bare invocation.
    pub args: String,
}

/// Resolve `input` against the session's command registry.
///
/// The input must be a trimmed `/` submission: the first whitespace-delimited
/// token after the `/` keys the registry, and everything after that token — with
/// its surrounding whitespace trimmed — is the invocation's arguments. A token
/// boundary separates commands, so `/teamword` names no command when `/team`
/// exists, and an input outside the registry resolves nothing.
pub(crate) fn resolve_plugin_command(
    input: &str,
    registry: &BTreeMap<String, PluginCommand>,
) -> Option<ResolvedCommand> {
    let body = input.trim().strip_prefix('/')?;
    let (token, rest) = match body.find(char::is_whitespace) {
        Some(end) => (&body[..end], body[end..].trim()),
        None => (body, ""),
    };
    let command = registry.get(token)?.clone();
    Some(ResolvedCommand {
        command,
        args: rest.to_string(),
    })
}

impl ResolvedCommand {
    /// The prompt this invocation runs: the command's instruction, followed by
    /// the arguments the user supplied when there are any.
    ///
    /// The composed text is the prompt from here on — the intake row, the turn,
    /// and everything downstream read this one string.
    pub(crate) fn compose_prompt(self) -> String {
        if self.args.is_empty() {
            return self.command.instruction;
        }
        format!("{}\n\n{}", self.command.instruction, self.args)
    }
}

/// The prompt a plugin command invocation runs, or `None` when `input` names no
/// command the registry holds.
///
/// The composed prompt is the whole of what a dispatcher needs, so it is what
/// leaves the runtime: one boundary parses the submission, and every consumer —
/// the stage that accepts a surface submit and a mode that serves a confirmed
/// palette row — reads the same string.
pub fn resolve_plugin_prompt(
    input: &str,
    registry: &BTreeMap<String, PluginCommand>,
) -> Option<String> {
    resolve_plugin_command(input, registry).map(ResolvedCommand::compose_prompt)
}

pub const SLASH_COMMAND_ORDER: [SlashCommand; 14] = [
    SlashCommand::Compact,
    SlashCommand::Uncompact,
    SlashCommand::Mcp,
    SlashCommand::Help,
    SlashCommand::Stats,
    SlashCommand::Status,
    SlashCommand::Models,
    SlashCommand::Agent,
    SlashCommand::New,
    SlashCommand::Session,
    SlashCommand::Theme,
    SlashCommand::Skills,
    SlashCommand::Plugins,
    SlashCommand::Tools,
];

/// One inline-slash row: a host command, or a command a plugin registered.
///
/// The row's label is the whole of what the surface writes back, so the two are
/// told apart here, at the boundary that produced them, and no consumer parses a
/// label to find out which it holds. A plugin row carries the summary the host
/// published, so the drawer writes the label and the sentence beside it without
/// looking either up.
#[derive(Debug, Clone, PartialEq)]
pub enum InlineSlashSuggestion {
    /// A host slash command.
    Host(SlashCommand),
    /// A command a plugin registered.
    Plugin(PluginCommandSummary),
}

impl InlineSlashSuggestion {
    /// The label the row renders and the surface writes back.
    pub fn label(&self) -> String {
        match self {
            Self::Host(command) => command.label().to_string(),
            Self::Plugin(command) => format!("/{}", command.name),
        }
    }
}

/// The inline-slash rows `input` offers: the host rows first, then the commands
/// the session's plugins registered.
///
/// One match rule covers both pools: a row shows while its label — the name
/// behind the `/` — holds what the user typed behind the `/` as a subsequence,
/// in order and in any case. The rows keep their declaration order; nothing
/// ranks them. A plugin row's description is content the row displays, so it
/// matches nothing. Text past a command token therefore matches nothing and the
/// list closes.
pub fn filter_inline_slash_suggestions(
    input: &str,
    plugin_commands: &[PluginCommandSummary],
) -> Vec<InlineSlashSuggestion> {
    if !input.starts_with('/') {
        return Vec::new();
    }

    let query = input.trim_start_matches('/').to_ascii_lowercase();
    let host_rows = SLASH_COMMAND_ORDER
        .iter()
        .copied()
        .filter(|command| {
            let candidate = command.label().trim_start_matches('/').to_ascii_lowercase();
            fuzzy_matches(&query, &candidate)
        })
        .map(InlineSlashSuggestion::Host);
    let plugin_rows = plugin_commands
        .iter()
        .filter(|command| fuzzy_matches(&query, &command.name.to_ascii_lowercase()))
        .cloned()
        .map(InlineSlashSuggestion::Plugin);

    host_rows.chain(plugin_rows).collect()
}

pub fn parse_slash_command(input: &str) -> SlashParseResult {
    let trimmed = input.trim();
    if !trimmed.starts_with('/') {
        return SlashParseResult::NotSlash;
    }

    let command = trimmed.to_ascii_lowercase();
    let parsed = match command.as_str() {
        "/compact" => Some(SlashCommand::Compact),
        "/uncompact" => Some(SlashCommand::Uncompact),
        "/mcp" => Some(SlashCommand::Mcp),
        "/help" => Some(SlashCommand::Help),
        "/stats" => Some(SlashCommand::Stats),
        "/status" => Some(SlashCommand::Status),
        "/models" => Some(SlashCommand::Models),
        "/agent" => Some(SlashCommand::Agent),
        "/new" => Some(SlashCommand::New),
        "/session" => Some(SlashCommand::Session),
        "/theme" => Some(SlashCommand::Theme),
        "/skills" => Some(SlashCommand::Skills),
        "/plugins" => Some(SlashCommand::Plugins),
        "/tools" => Some(SlashCommand::Tools),
        _ => {
            // Check for /session <id> prefix match
            if command.starts_with("/session ") {
                Some(SlashCommand::Session)
            } else {
                None
            }
        }
    };

    if let Some(command) = parsed {
        return SlashParseResult::Command(command);
    }

    SlashParseResult::Unknown(trimmed.to_string())
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/protocol/slash_tools.rs"]
mod slash_tools_test;

// endregion: --- Tests
