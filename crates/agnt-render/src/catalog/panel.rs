//! The words every info panel prints: its label, its column names, the head its
//! rows sit under, and the controls line its hint row carries.
//!
//! The words are data, so both surfaces print the same row: the TUI paints them
//! into cells and the TTY writes them as text, and neither spells a column name,
//! a title, or a controls line of its own.

// region:    --- Types

/// The label the MCP panel draws in its title.
pub const MCP_TITLE: &str = "MCPs";

/// The column names the MCP table draws, in its spelling and order: the server
/// name, the tools it makes visible, and the state icon its row carries.
pub const MCP_HEADER: [&str; 3] = ["Name", "Visible tools", "Status"];

/// The MCP panel's controls line: the keys its rows answer.
pub const MCP_CONTROLS_LINE: &str = "↑/↓ select · type to filter · Enter/Space toggle · Esc close";

/// The label the plugins panel draws in its title.
pub const PLUGINS_TITLE: &str = "Plugins";

/// The column names the plugins table draws, in its spelling and order: the
/// plugin name, the version it declares, and the disposition the host gave it.
pub const PLUGINS_HEADER: [&str; 3] = ["Name", "Version", "State"];

/// The plugins panel's controls line. The panel is read-only, so the line names
/// the filter and the close key and no action key.
pub const PLUGINS_CONTROLS_LINE: &str = "↑/↓ select · type to filter · Esc close";

/// The label the skills panel draws in its title.
pub const SKILLS_TITLE: &str = "Skills";

/// The head the skills panel sets above its rows.
pub const SKILLS_HEAD: &str = "Discoverable skills";

/// What the skills panel says when discovery found no skill to list.
pub const SKILLS_EMPTY_STATE: &str = "No discoverable skills available.";

/// The cell a value a plugin does not declare reads as: the dash a skipped row's
/// version cell carries and an empty declaration list prints.
pub const DECLARED_NONE: &str = "—";

/// The word a plugin the host loaded reads as in its row and its details.
pub const PLUGIN_LOADED: &str = "loaded";

/// The word a plugin the host skipped reads as in its row and its details.
pub const PLUGIN_SKIPPED: &str = "skipped";

/// The word a plugin the host is still loading reads as in its row and its
/// details.
pub const PLUGIN_LOADING: &str = "loading";

/// The keys every scrollable panel (Help, Status, Skills) shows in its title.
pub const SCROLL_CONTROLS_LINE: &str = "↑/↓ · PgUp/PgDn · Esc";

/// The icon an MCP server's row draws when it is enabled and up.
pub const MCP_ICON_ENABLED: &str = "🟢";

/// The icon an MCP server's row draws when the session turned it off.
pub const MCP_ICON_DISABLED: &str = "⚪";

/// The icon an MCP server's row draws when its connect failed.
pub const MCP_ICON_FAILED: &str = "🔴";

/// The icon an MCP server's row draws while its connect is still in flight.
pub const MCP_ICON_CONNECTING: &str = "🟡";

/// The word an enabled server reads as in a details line.
pub const MCP_STATE_ENABLED: &str = "enabled";

/// The word a disabled server reads as in a details line.
pub const MCP_STATE_DISABLED: &str = "disabled";

/// The word a server whose connect failed reads as in a details line.
pub const MCP_STATE_FAILED: &str = "failed";

/// The word a server whose connect is still in flight reads as in a details
/// line.
pub const MCP_STATE_CONNECTING: &str = "connecting";

/// The row that stands in for a failure reason a details cut could not show
/// whole: the reason's head stays on screen, and this says where the rest is.
pub const MCP_DETAILS_CUT_MARKER: &str = "… full reason in the log";

/// The label the tools panel draws in its title.
pub const TOOLS_TITLE: &str = "Tools";

/// The column names the tools table draws, in its spelling and order: the tool
/// name, the permission action its row answers, and whether the persona's
/// surface shows it.
pub const TOOLS_HEADER: [&str; 3] = ["Tool", "Permission", "Visible"];

/// The tools panel's controls line: the keys its rows answer.
pub const TOOLS_CONTROLS_LINE: &str = "↑/↓ select · type to filter · Esc close";

/// What the tools panel says when the active persona's surface carries no tool.
pub const TOOLS_EMPTY_STATE: &str = "No tools available on the active persona's surface.";

/// The word a tool the session allows reads as in its permission cell.
pub const TOOLS_ACTION_ALLOW: &str = "allow";

/// The word a tool that asks before it runs reads as in its permission cell.
pub const TOOLS_ACTION_ASK: &str = "ask";

/// The word a tool the session denies reads as in its permission cell.
pub const TOOLS_ACTION_DENY: &str = "deny";

/// The word a tool the persona's surface shows reads as in its visibility cell.
pub const TOOLS_VISIBLE_SHOWN: &str = "shown";

/// The word a tool the persona's surface hides reads as in its visibility cell.
pub const TOOLS_VISIBLE_HIDDEN: &str = "hidden";

// endregion: --- Types

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/catalog/tools.rs"]
mod tools_test;

// endregion: --- Tests
