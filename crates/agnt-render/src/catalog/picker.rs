//! The words every picker table prints: its column names, the hint above them, and
//! the message its empty state says.
//!
//! The words are data, so both surfaces print the same row: the TUI paints them into
//! cells and the TTY writes them as text, and neither spell a column name or an
//! empty state of its own.

// region:    --- Types

/// The column names the model table draws, in its spelling and order. The two
/// marker cells carry no name.
pub const MODEL_HEADER: [&str; 3] = ["MODEL", "CTX", "PRICE"];

/// The column names the persona table draws.
pub const AGENT_HEADER: [&str; 3] = ["Agent", "Description", "A"];

/// The column name the theme table draws.
pub const THEME_HEADER: [&str; 1] = ["Theme"];

/// The column name the level table draws.
pub const LEVEL_HEADER: [&str; 1] = ["Level"];

/// The command palette's column names, in its spelling and order.
pub const PALETTE_HEADER: [&str; 2] = ["Action", "Summary"];

/// The hint the theme picker shows above its table, in place of a query line: the
/// picker has no query, so the row is the command it answers.
pub const THEME_HINT: &str = "Select a color theme";

/// What the model picker says when the config resolved no model.
pub const MODEL_EMPTY_STATE: &str = "No models available in cached startup config.";

/// What the persona picker says when no persona exists to offer.
pub const AGENT_EMPTY_STATE: &str = "No agent personas found. Create .agents/<name>.md files.";

/// What the session picker says when the store holds no session.
pub const SESSION_EMPTY_STATE: &str = "No sessions found. Start a new session with /new.";

/// What the theme picker says when the render layer lists no theme.
pub const THEME_EMPTY_STATE: &str = "No themes available";

/// What the level popup says when the model lists no level for the query.
pub const LEVEL_EMPTY_STATE: &str = "No level matches the query.";

/// One launcher row: the label the palette's Action column draws, and the sentence
/// its Summary column carries beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LauncherRow {
    pub label: &'static str,
    pub summary: &'static str,
}

/// The launcher's rows, in the order the palette lists them: the actions a surface
/// answers, which are its own panels and pickers rather than its slash commands.
pub const LAUNCHER_ROWS: [LauncherRow; 10] = [
    LauncherRow {
        label: "Help",
        summary: "View key help",
    },
    LauncherRow {
        label: "Status",
        summary: "View runtime status",
    },
    LauncherRow {
        label: "MCPs",
        summary: "Enable or disable MCP servers",
    },
    LauncherRow {
        label: "Skills",
        summary: "List available skills",
    },
    LauncherRow {
        label: "Plugins",
        summary: "List loaded and skipped plugins",
    },
    LauncherRow {
        label: "Models",
        summary: "Switch the active model",
    },
    LauncherRow {
        label: "Agents",
        summary: "Switch the active agent",
    },
    LauncherRow {
        label: "Sessions",
        summary: "Switch to an existing session",
    },
    LauncherRow {
        label: "Theme",
        summary: "Change the color theme",
    },
    LauncherRow {
        label: "Tools",
        summary: "Show the active persona's tools and permissions",
    },
];

// endregion: --- Types
