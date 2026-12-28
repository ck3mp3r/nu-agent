//! The panel tables' shared fixtures: the cells each table's goldens are measured
//! with, and the rows they compose.

use agnt_kernel::{PluginCapability, PluginCommandSummary};
use agnt_runtime::protocol::skills::{DiscoverableSkill, SkillSource};
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::facts::PluginCell;

// region:    --- Fixtures

/// The marker a table puts in front of its highlighted row, and the blanks in front of
/// the rest: the selection column the TUI's tables carve out before their data columns.
const HIGHLIGHT: &str = "\u{276f} ";
const PLAIN: &str = "  ";

/// The width the MCP goldens are measured at: wide enough for the full table and a
/// controls line the head holds whole.
const MCP_TABLE: usize = 70;

/// The MCP table's columns at [`MCP_TABLE`] less the marker: the name column takes what
/// the count's fourteen cells, the icon's six, and the two gaps leave.
const MCP_NAME_COLUMN: usize = 46;
const MCP_COUNT_COLUMN: usize = 14;

/// The width the plugins goldens are measured at.
const PLUGINS_TABLE: usize = 60;

/// The plugins table's columns at [`PLUGINS_TABLE`] less the marker: the name column
/// takes what the version's seven cells, the state's twelve, and the two gaps leave.
const PLUGINS_NAME_COLUMN: usize = 37;
const PLUGINS_VERSION_COLUMN: usize = 7;
const PLUGINS_STATE_COLUMN: usize = 12;

/// The width the skills goldens are measured at: wide enough for one row per skill.
const SKILLS_TABLE: usize = 80;

/// The width the tools goldens are measured at: wide enough for the full table and a
/// controls line the head holds whole.
const TOOLS_TABLE: usize = 70;

/// The tools table's columns at [`TOOLS_TABLE`] less the marker: the name column takes
/// what the permission's ten cells, the visibility's seven, and the two gaps leave.
const TOOLS_NAME_COLUMN: usize = 49;
const TOOLS_PERMISSION_COLUMN: usize = 10;
const TOOLS_VISIBLE_COLUMN: usize = 7;

/// The paint a surface that may colour uses.
pub(super) fn painted() -> LoopPaint {
    LoopPaint {
        use_color: true,
        theme: agnt_render::Theme::from(&agnt_render::ThemeName::default().resolve()),
        ..LoopPaint::default()
    }
}

/// The width an MCP golden is measured at.
pub(super) fn mcp_width() -> usize {
    MCP_TABLE
}

/// The width a plugins golden is measured at.
pub(super) fn plugins_width() -> usize {
    PLUGINS_TABLE
}

/// The width a skills golden is measured at.
pub(super) fn skills_width() -> usize {
    SKILLS_TABLE
}

/// The width a tools golden is measured at.
pub(super) fn tools_width() -> usize {
    TOOLS_TABLE
}

/// One server's lifecycle, as the runtime projects it.
pub(super) fn server(
    name: &str,
    enabled: bool,
    connected: bool,
    tools: &[&str],
    reason: Option<&str>,
) -> McpServerLifecycle {
    McpServerLifecycle {
        name: name.to_string(),
        configured: true,
        enabled,
        connected,
        connecting: false,
        visible_tool_names: tools.iter().map(|tool| (*tool).to_string()).collect(),
        failure_reason: reason.map(str::to_string),
    }
}

/// The servers a session runs: one up with two tools, one that failed to connect,
/// one off.
pub(super) fn servers() -> Vec<McpServerLifecycle> {
    vec![
        server(
            "playwright",
            true,
            true,
            &["playwright__click", "playwright__navigate"],
            None,
        ),
        server("notes", true, false, &[], Some("connect timed out")),
        server("legacy", false, false, &[], None),
    ]
}

/// One discoverable skill, as discovery reports it.
pub(super) fn skill(
    name: &str,
    source: SkillSource,
    description: Option<&str>,
) -> DiscoverableSkill {
    DiscoverableSkill {
        name: name.to_string(),
        source,
        description: description.map(str::to_string),
    }
}

/// One plugin the host loaded, with the declarations it carried.
pub(super) fn loaded(name: &str, version: &str) -> PluginCell {
    PluginCell::Loaded {
        name: name.to_string(),
        version: version.to_string(),
        capabilities: vec![PluginCapability::OnPrompt],
        tools: vec!["count_words".to_string()],
        commands: vec![PluginCommandSummary {
            name: "count".to_string(),
            description: "count the words".to_string(),
        }],
    }
}

/// The MCP table's column names over the cells they name, under the blanks of an
/// unhighlighted row.
pub(super) fn mcp_header() -> String {
    format!(
        "{PLAIN}{:<MCP_NAME_COLUMN$} {:<MCP_COUNT_COLUMN$} {}",
        "Name", "Visible tools", "Status"
    )
    .trim_end()
    .to_string()
}

/// One MCP row's bytes under `marker`: the highlighted row wears [`HIGHLIGHT`] and the
/// rest wear blanks.
pub(super) fn mcp_row_marked(marker: &str, name: &str, count: &str, icon: &str) -> String {
    format!("{marker}{name:<MCP_NAME_COLUMN$} {count:<MCP_COUNT_COLUMN$} {icon}")
        .trim_end()
        .to_string()
}

/// The MCP panel's head row: its label and the controls line the panel carries.
pub(super) fn mcp_head() -> String {
    "MCPs (↑/↓ select · type to filter · Enter/Space toggle · Esc close)".to_string()
}

/// The query line a panel's head becomes while a filter narrows it.
pub(super) fn query_head(filter: &str) -> String {
    format!("Query: {filter}")
}

/// The highlighted row's marker.
pub(super) fn highlight() -> &'static str {
    HIGHLIGHT
}

/// The plugins table's column names over the cells they name, under the blanks of an
/// unhighlighted row.
pub(super) fn plugins_header() -> String {
    format!(
        "{PLAIN}{:<PLUGINS_NAME_COLUMN$} {:<PLUGINS_VERSION_COLUMN$} {:<PLUGINS_STATE_COLUMN$}",
        "Name", "Version", "State"
    )
    .trim_end()
    .to_string()
}

/// One plugin row's bytes under `marker`.
pub(super) fn plugins_row_marked(marker: &str, name: &str, version: &str, state: &str) -> String {
    format!(
        "{marker}{name:<PLUGINS_NAME_COLUMN$} {version:<PLUGINS_VERSION_COLUMN$} {state:<PLUGINS_STATE_COLUMN$}"
    )
    .trim_end()
    .to_string()
}

/// The plugins panel's head row: its label and the controls line the panel carries.
pub(super) fn plugins_head() -> String {
    "Plugins (↑/↓ select · type to filter · Esc close)".to_string()
}

/// The tools panel's head row: its label and the controls line the panel carries.
pub(super) fn tools_head() -> String {
    "Tools (↑/↓ select · type to filter · Esc close)".to_string()
}

/// The tools table's column names over the cells they name, under the blanks of an
/// unhighlighted row.
pub(super) fn tools_header() -> String {
    format!(
        "{PLAIN}{:<TOOLS_NAME_COLUMN$} {:<TOOLS_PERMISSION_COLUMN$} {:<TOOLS_VISIBLE_COLUMN$}",
        "Tool", "Permission", "Visible"
    )
    .trim_end()
    .to_string()
}

/// One tool row's bytes under `marker`.
pub(super) fn tools_row_marked(
    marker: &str,
    name: &str,
    permission: &str,
    visible: &str,
) -> String {
    format!(
        "{marker}{name:<TOOLS_NAME_COLUMN$} {permission:<TOOLS_PERMISSION_COLUMN$} {visible:<TOOLS_VISIBLE_COLUMN$}"
    )
    .trim_end()
    .to_string()
}

// endregion:    --- Fixtures
