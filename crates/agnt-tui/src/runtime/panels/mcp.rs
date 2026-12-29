use ratatui::layout::Constraint;
use unicode_width::UnicodeWidthStr;

use agnt_render::catalog::panel::{MCP_CONTROLS_LINE, MCP_HEADER, MCP_TITLE};

use crate::{
    runtime::{
        panels::{PICKER_HIGHLIGHT_SYMBOL, picker_query_line, popup_title},
        render::frame::{TABLE_HEADER_ROWS, TABLE_WINDOW_SPARE_ROWS, picker_column_budgets},
        status::format::ellipsize,
    },
    state::McpSkillsState,
};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct McpTableModel {
    pub(in crate::runtime) controls_line: String,
    pub(in crate::runtime) columns: Vec<String>,
    pub(in crate::runtime) rows: Vec<[String; 3]>,
    pub(in crate::runtime) selected: Option<usize>,
    /// The index of the first server the windowed rows paint, so a click on a
    /// painted row names its server.
    pub(in crate::runtime) window_start: usize,
    /// The servers the model walked before it windowed them: the row content the
    /// window is cut from, so the surface's bar tracks the window over all of it.
    pub(in crate::runtime) content_rows: usize,
    pub(in crate::runtime) overflow_cue: Option<String>,
}

pub(crate) const MCP_STATUS_COLUMN_WIDTH: u16 = 6;

/// The MCP table's column constraints: the server name, the visible tool count,
/// and the status icon. Shared with the renderer so the ellipsize budgets come
/// from the constraints the table resolves.
pub(in crate::runtime) const MCP_TABLE_COLUMNS: [Constraint; 3] = [
    Constraint::Min(18),
    Constraint::Length(14),
    Constraint::Length(MCP_STATUS_COLUMN_WIDTH),
];

/// Column spacing of the MCP table.
pub(in crate::runtime) const MCP_TABLE_COLUMN_SPACING: u16 = 1;

/// The MCP table's highlight symbol; its width is the selection column the
/// table carves out before it lays out the data columns.
pub(in crate::runtime) const MCP_TABLE_HIGHLIGHT_SYMBOL: &str = PICKER_HIGHLIGHT_SYMBOL;

// endregion: --- Types

// region:    --- Functions

pub(crate) fn mcp_panel_controls_line() -> &'static str {
    MCP_CONTROLS_LINE
}

/// The MCPs panel title: the panel label with its optional overflow cue and no
/// keys hint.
pub(in crate::runtime) fn mcp_panel_title(overflow_cue: Option<&str>, popup_width: u16) -> String {
    popup_title(MCP_TITLE, overflow_cue, popup_width)
}

/// The rows the MCP table paints in a band of `table_height` rows: the table
/// header and the model's spare window row come off. The model windows its rows
/// to this and the arm's column budgets read it as the surface's viewport.
pub(in crate::runtime) fn mcp_table_visible_rows(table_height: u16) -> usize {
    usize::from(
        table_height
            .saturating_sub(TABLE_HEADER_ROWS)
            .saturating_sub(TABLE_WINDOW_SPARE_ROWS),
    )
}

impl McpSkillsState {
    /// The MCPs panel's table model: the cells each visible row paints, the
    /// selected row's index among them, and the cue that says what the window
    /// hides.
    pub(in crate::runtime) fn mcp_table_model(
        &self,
        table_width: u16,
        table_height: u16,
    ) -> McpTableModel {
        // The table carves out the selection column and the column spacing before
        // it resolves the constraints, so derive the Name cell budget from the
        // width the solver gives that column instead of assuming the fixed
        // overhead fits: below a 42-column table the Name minimum pins that column
        // and the budget follows it down instead of undershooting.
        let budgets = picker_column_budgets(
            table_width,
            UnicodeWidthStr::width(MCP_TABLE_HIGHLIGHT_SYMBOL) as u16,
            MCP_TABLE_COLUMN_SPACING,
            &MCP_TABLE_COLUMNS,
        );
        let name_budget = budgets.first().copied().unwrap_or_default();
        let columns = MCP_HEADER.iter().map(|name| name.to_string()).collect();
        let query = self.mcp_panel_query();
        let all_rows = self
            .mcp_servers_filtered()
            .iter()
            .map(|server| {
                let visible_tools = self
                    .mcp_visible_tool_count_for_server_name(server.name.as_str())
                    .to_string();
                [
                    ellipsize(&server.name, name_budget),
                    visible_tools,
                    server.state.icon().to_string(),
                ]
            })
            .collect::<Vec<_>>();

        let selected_global = if all_rows.is_empty() {
            None
        } else {
            Some(
                self.mcp_panel_selection
                    .min(all_rows.len().saturating_sub(1)),
            )
        };

        let visible_body_rows = mcp_table_visible_rows(table_height);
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
                "↑/↓ select · Enter/Space toggle · Esc close · {}-{} / {}",
                start,
                end,
                all_rows.len()
            ))
        } else {
            None
        };

        // The controls line renders into a one-row rect with no wrap, so it must
        // fit the rendered width itself — an over-wide line hard-clips without a
        // marker at the popup's minimum width.
        let controls_line = if query.is_empty() {
            ellipsize(mcp_panel_controls_line(), table_width as usize)
        } else {
            ellipsize(&picker_query_line(query), table_width as usize)
        };

        McpTableModel {
            controls_line,
            columns,
            content_rows: all_rows.len(),
            rows,
            selected,
            window_start,
            overflow_cue,
        }
    }
}

// endregion: --- Functions
