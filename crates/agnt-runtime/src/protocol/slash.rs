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

pub const SLASH_COMMAND_ORDER: [SlashCommand; 13] = [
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
];

pub fn filter_inline_slash_suggestions(input: &str) -> Vec<SlashCommand> {
    if !input.starts_with('/') {
        return Vec::new();
    }

    let query = input.trim_start_matches('/').to_ascii_lowercase();
    SLASH_COMMAND_ORDER
        .iter()
        .copied()
        .filter(|command| {
            let candidate = command.label().trim_start_matches('/').to_ascii_lowercase();
            candidate.starts_with(query.as_str())
        })
        .collect()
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
