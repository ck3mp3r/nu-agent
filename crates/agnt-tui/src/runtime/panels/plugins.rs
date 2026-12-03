use agnt_kernel::{PluginCapability, PluginCommandSummary};
use ratatui::{layout::Constraint, text::Line};
use unicode_width::UnicodeWidthStr;

use crate::{
    runtime::{
        panels::{PICKER_HIGHLIGHT_SYMBOL, picker_query_line, popup_title, wrap_at_ascii_spaces},
        render::frame::picker_column_budgets,
        status::format::ellipsize,
    },
    state::AppState,
};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct PluginsTableModel {
    pub(in crate::runtime) controls_line: String,
    pub(in crate::runtime) columns: Vec<String>,
    pub(in crate::runtime) rows: Vec<PluginTableRow>,
    pub(in crate::runtime) selected: Option<usize>,
    pub(in crate::runtime) overflow_cue: Option<String>,
}

/// One plugin table row: the cells the table paints, and whether the host
/// skipped the plugin the row names.
///
/// The flag is derived from the entry's own `loaded` bit at model time, so the
/// row's style follows the fact and nothing display-shaped is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct PluginTableRow {
    pub(in crate::runtime) cells: [String; 3],
    pub(in crate::runtime) skipped: bool,
}

/// The plugin table's column constraints: the plugin name, its version, and the
/// loaded/skipped state the row reads. Shared with the renderer so the ellipsize
/// budgets come from the constraints the table resolves. What a plugin declares
/// — capabilities, tools, commands — belongs to the details pane, not the row.
pub(in crate::runtime) const PLUGINS_TABLE_COLUMNS: [Constraint; 3] = [
    Constraint::Min(10),
    Constraint::Length(6),
    Constraint::Min(12),
];

/// Column spacing of the plugin table.
pub(in crate::runtime) const PLUGINS_TABLE_COLUMN_SPACING: u16 = 1;

// endregion: --- Types

// region:    --- Functions

/// The plugin panel's controls line. The panel is read-only, so the line names
/// the filter and the close key and no action key.
pub(crate) fn plugins_panel_controls_line() -> &'static str {
    "↑/↓ select · type to filter · Esc close"
}

/// The Plugins panel title: the panel label with its optional overflow cue and
/// no keys hint.
pub(in crate::runtime) fn plugins_panel_title(
    overflow_cue: Option<&str>,
    popup_width: u16,
) -> String {
    popup_title("Plugins", None, overflow_cue, popup_width)
}

pub(in crate::runtime) fn plugins_table_model(
    state: &AppState,
    table_width: u16,
    table_height: u16,
) -> PluginsTableModel {
    // The table carves out the selection column and the column spacing before
    // it resolves the constraints, so each cell budget comes from the width the
    // solver gives that column instead of an assumed overhead.
    let budgets = picker_column_budgets(
        table_width,
        UnicodeWidthStr::width(PICKER_HIGHLIGHT_SYMBOL) as u16,
        PLUGINS_TABLE_COLUMN_SPACING,
        &PLUGINS_TABLE_COLUMNS,
    );
    let name_budget = budgets.first().copied().unwrap_or_default();
    let version_budget = budgets.get(1).copied().unwrap_or_default();
    let plugins = state.status.plugin.plugins_filtered();
    let all_rows = plugins
        .iter()
        .map(|plugin| PluginTableRow {
            cells: [
                ellipsize(&plugin.name, name_budget),
                ellipsize(plugin_declared_cell(&plugin.version), version_budget),
                plugin_disposition(plugin.loaded).to_string(),
            ],
            skipped: !plugin.loaded,
        })
        .collect::<Vec<_>>();

    let selected_global = if all_rows.is_empty() {
        None
    } else {
        Some(
            state
                .status
                .plugin
                .selection
                .min(all_rows.len().saturating_sub(1)),
        )
    };

    let table_view_rows = table_height.saturating_sub(1) as usize;
    let visible_body_rows = table_view_rows.saturating_sub(1);
    let (window_start, window_len) = if visible_body_rows == 0 || all_rows.is_empty() {
        (0, 0)
    } else {
        let max_start = all_rows.len().saturating_sub(visible_body_rows);
        let start = selected_global
            .unwrap_or(0)
            .saturating_sub(visible_body_rows.saturating_sub(1))
            .min(max_start);
        (start, visible_body_rows)
    };

    let rows = all_rows
        .iter()
        .skip(window_start)
        .take(window_len)
        .cloned()
        .collect::<Vec<_>>();

    let selected = selected_global.and_then(|global| {
        if global >= window_start && global < window_start.saturating_add(rows.len()) {
            Some(global.saturating_sub(window_start))
        } else {
            None
        }
    });

    let overflow_cue = if all_rows.len() > window_len && window_len > 0 {
        let start = window_start.saturating_add(1);
        let end = window_start.saturating_add(window_len).min(all_rows.len());
        Some(format!(
            "{} · {start}-{end} / {}",
            plugins_panel_controls_line(),
            all_rows.len()
        ))
    } else {
        None
    };

    // The controls line renders into a one-row rect with no wrap, so it must
    // fit the rendered width itself — an over-wide line hard-clips without a
    // marker at the popup's minimum width.
    let query = state.status.plugin.query();
    let controls_line = if query.is_empty() {
        ellipsize(plugins_panel_controls_line(), table_width as usize)
    } else {
        ellipsize(&picker_query_line(query), table_width as usize)
    };

    PluginsTableModel {
        controls_line,
        columns: vec![
            "Name".to_string(),
            "Version".to_string(),
            "State".to_string(),
        ],
        rows,
        selected,
        overflow_cue,
    }
}

/// The details stack for the selected plugin, head first: the identity row, and
/// then what the plugin declares — or, for a plugin the host skipped, the error
/// that stopped it.
pub(crate) fn plugins_selected_details_lines(state: &AppState) -> Vec<Line<'static>> {
    let Some(plugin) = state.status.plugin.selected_plugin() else {
        return Vec::new();
    };
    let disposition = plugin_disposition(plugin.loaded);
    let mut lines = vec![Line::from(format!(
        "Plugin: {} ({disposition})",
        plugin.name
    ))];
    if plugin.loaded {
        lines.push(Line::from(format!(
            "Version: {}",
            plugin_declared_cell(&plugin.version)
        )));
        lines.push(Line::from(format!(
            "Capabilities: {}",
            plugin_capabilities_summary(&plugin.capabilities)
        )));
        let tools = if plugin.tools.is_empty() {
            "—".to_string()
        } else {
            plugin.tools.join(", ")
        };
        lines.push(Line::from(format!("Tools: {tools}")));
        lines.push(Line::from(format!(
            "Commands: {}",
            plugin_commands_summary(&plugin.commands)
        )));
    } else {
        lines.push(Line::from(format!(
            "Error: {}",
            plugin.error.as_deref().unwrap_or("—")
        )));
    }
    lines
}

/// The rows the plugin details pane paints: the details stack wrapped to the
/// pane's width and cut to its height, head first, so the reader keeps the
/// identity row and the error a skipped plugin carries.
pub(crate) fn plugins_painted_details_rows(
    state: &AppState,
    details_height: u16,
    details_width: u16,
) -> Vec<Line<'static>> {
    plugin_details_rows(
        &plugins_selected_details_lines(state),
        details_width,
        details_height,
    )
}

// endregion: --- Functions

// region:    --- Support

/// A cell's text for a value the manifest may leave empty: the value, or a dash
/// when the plugin declares none — a skipped plugin declares nothing.
fn plugin_declared_cell(value: &str) -> &str {
    if value.is_empty() { "—" } else { value }
}

/// The plugin's disposition as one word: the row's state cell and the details'
/// identity line read the same vocabulary.
fn plugin_disposition(loaded: bool) -> &'static str {
    if loaded { "loaded" } else { "skipped" }
}

/// The declared capabilities as one cell: their wire names in declaration
/// order, or a dash when the plugin declares none.
fn plugin_capabilities_summary(capabilities: &[PluginCapability]) -> String {
    if capabilities.is_empty() {
        return "—".to_string();
    }
    capabilities
        .iter()
        .map(|capability| capability.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The registered commands as one cell: their names in declaration order, or a
/// dash when the plugin registered none — a skipped plugin registers nothing.
fn plugin_commands_summary(commands: &[PluginCommandSummary]) -> String {
    if commands.is_empty() {
        return "—".to_string();
    }
    commands
        .iter()
        .map(|command| command.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn plugin_details_rows(lines: &[Line<'static>], width: u16, max_rows: u16) -> Vec<Line<'static>> {
    let max_rows = usize::from(max_rows);
    let mut rows: Vec<Line<'static>> = Vec::new();
    for line in lines {
        if rows.len() >= max_rows {
            break;
        }
        let text = line.to_string();
        rows.extend(
            wrap_at_ascii_spaces(&text, width)
                .into_iter()
                .map(Line::from),
        );
    }
    rows.truncate(max_rows);
    rows
}

// endregion: --- Support
