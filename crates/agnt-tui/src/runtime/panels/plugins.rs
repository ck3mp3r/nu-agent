use agnt_kernel::{PluginCapability, PluginCommandSummary};
use agnt_render::catalog::panel::{
    DECLARED_NONE, PLUGIN_LOADED, PLUGIN_LOADING, PLUGIN_SKIPPED, PLUGINS_CONTROLS_LINE,
    PLUGINS_HEADER, PLUGINS_TITLE,
};
use ratatui::{layout::Constraint, text::Line};
use unicode_width::UnicodeWidthStr;

use crate::{
    runtime::{
        panels::{PICKER_HIGHLIGHT_SYMBOL, picker_query_line, popup_title, wrap_at_ascii_spaces},
        render::frame::{TABLE_HEADER_ROWS, TABLE_WINDOW_SPARE_ROWS, picker_column_budgets},
        status::format::ellipsize,
    },
    state::{PluginEntry, PluginRowState, PluginState},
    view::TuiView,
};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct PluginsTableModel {
    pub(in crate::runtime) controls_line: String,
    pub(in crate::runtime) columns: Vec<String>,
    pub(in crate::runtime) rows: Vec<PluginTableRow>,
    pub(in crate::runtime) selected: Option<usize>,
    /// The index of the first plugin the windowed rows paint.
    pub(in crate::runtime) window_start: usize,
    /// The plugins the model walked before it windowed them: the row content the
    /// window is cut from, so the surface's bar tracks the window over all of it.
    pub(in crate::runtime) content_rows: usize,
    pub(in crate::runtime) overflow_cue: Option<String>,
}

/// One plugin table row: the cells the table paints, and where the plugin the
/// row names stands.
///
/// The state is carried from the entry at model time, so the row's style
/// follows the fact and nothing display-shaped is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct PluginTableRow {
    pub(in crate::runtime) cells: [String; 3],
    pub(in crate::runtime) state: PluginRowState,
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
    PLUGINS_CONTROLS_LINE
}

/// The Plugins panel title: the panel label with its optional overflow cue and
/// no keys hint.
pub(in crate::runtime) fn plugins_panel_title(
    overflow_cue: Option<&str>,
    popup_width: u16,
) -> String {
    popup_title(PLUGINS_TITLE, overflow_cue, popup_width)
}

/// The rows the plugin table paints in a band of `table_height` rows: the table
/// header and the model's spare window row come off. The model windows its rows
/// to this and the arm's column budgets read it as the surface's viewport.
pub(in crate::runtime) fn plugins_table_visible_rows(table_height: u16) -> usize {
    usize::from(
        table_height
            .saturating_sub(TABLE_HEADER_ROWS)
            .saturating_sub(TABLE_WINDOW_SPARE_ROWS),
    )
}

impl PluginState {
    /// The Plugins panel's table model: the cells each visible row paints, the
    /// selected row's index among them, and the cue that says what the window
    /// hides.
    pub(in crate::runtime) fn plugins_table_model(
        &self,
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
        let plugins = self.plugins_filtered();
        let all_rows = plugins
            .iter()
            .map(|plugin| PluginTableRow {
                cells: [
                    ellipsize(&plugin.name, name_budget),
                    ellipsize(plugin_declared_cell(&plugin.version), version_budget),
                    plugin.disposition().to_string(),
                ],
                state: plugin.state,
            })
            .collect::<Vec<_>>();

        let selected_global = if all_rows.is_empty() {
            None
        } else {
            Some(self.selection.min(all_rows.len().saturating_sub(1)))
        };

        let visible_body_rows = plugins_table_visible_rows(table_height);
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
        let query = self.query();
        let controls_line = if query.is_empty() {
            ellipsize(plugins_panel_controls_line(), table_width as usize)
        } else {
            ellipsize(&picker_query_line(query), table_width as usize)
        };

        PluginsTableModel {
            controls_line,
            columns: PLUGINS_HEADER.iter().map(|name| name.to_string()).collect(),
            content_rows: all_rows.len(),
            rows,
            selected,
            window_start,
            overflow_cue,
        }
    }

    /// The details stack for the selected plugin, head first: the identity row,
    /// and then what the plugin declares — or, for a plugin the host skipped,
    /// the error that stopped it.
    pub(crate) fn selected_details_lines(&self) -> Vec<Line<'static>> {
        self.selected_plugin()
            .map(TuiView::details_lines)
            .unwrap_or_default()
    }

    /// The rows the plugin details pane paints: the details stack wrapped to the
    /// pane's width and cut to its height, head first, so the reader keeps the
    /// identity row and the error a skipped plugin carries.
    pub(crate) fn painted_details_rows(
        &self,
        details_height: u16,
        details_width: u16,
    ) -> Vec<Line<'static>> {
        plugin_details_rows(
            &self.selected_details_lines(),
            details_width,
            details_height,
        )
    }
}

// endregion: --- Functions

// region:    --- TuiView

impl TuiView for PluginEntry {
    fn details_lines(&self) -> Vec<Line<'static>> {
        let disposition = self.disposition();
        let mut lines = vec![Line::from(format!("Plugin: {} ({disposition})", self.name))];
        match self.state {
            PluginRowState::Loaded => {
                lines.push(Line::from(format!(
                    "Version: {}",
                    plugin_declared_cell(&self.version)
                )));
                lines.push(Line::from(format!(
                    "Capabilities: {}",
                    self.capabilities.declared_summary()
                )));
                let tools = if self.tools.is_empty() {
                    DECLARED_NONE.to_string()
                } else {
                    self.tools.join(", ")
                };
                lines.push(Line::from(format!("Tools: {tools}")));
                lines.push(Line::from(format!(
                    "Commands: {}",
                    self.commands.declared_summary()
                )));
            }
            PluginRowState::Skipped => {
                lines.push(Line::from(format!(
                    "Error: {}",
                    self.error.as_deref().unwrap_or(DECLARED_NONE)
                )));
            }
            // A plugin whose load has not resolved it declares nothing yet, so
            // the identity row is the whole details pane.
            PluginRowState::Loading => {}
        }
        lines
    }

    fn disposition(&self) -> &'static str {
        match self.state {
            PluginRowState::Loading => PLUGIN_LOADING,
            PluginRowState::Loaded => PLUGIN_LOADED,
            PluginRowState::Skipped => PLUGIN_SKIPPED,
        }
    }
}

impl TuiView for [PluginCapability] {
    fn declared_summary(&self) -> String {
        if self.is_empty() {
            return DECLARED_NONE.to_string();
        }
        self.iter()
            .map(|capability| capability.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl TuiView for [PluginCommandSummary] {
    fn declared_summary(&self) -> String {
        if self.is_empty() {
            return DECLARED_NONE.to_string();
        }
        self.iter()
            .map(|command| command.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

// endregion: --- TuiView

// region:    --- Support

/// A cell's text for a value the manifest may leave empty: the value, or a dash
/// when the plugin declares none — a skipped plugin declares nothing.
fn plugin_declared_cell(value: &str) -> &str {
    if value.is_empty() {
        DECLARED_NONE
    } else {
        value
    }
}

/// The rows the details stack wraps into at `width`, cut to `max_rows`.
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
