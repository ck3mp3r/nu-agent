// region:    --- Modules

mod bottom_box;
mod mcp;
mod mcp_details;
mod palette;
mod pickers;
mod plugins;
mod scroll;
mod support;
mod tools;

pub(in crate::runtime) use bottom_box::{
    PERMISSION_CARD_ROWS, inline_slash_title, render_permission_controls,
};
#[cfg(test)]
pub(in crate::runtime) use mcp::MCP_TABLE_HIGHLIGHT_SYMBOL;
#[cfg(test)]
pub(crate) use mcp::{MCP_STATUS_COLUMN_WIDTH, mcp_panel_controls_line};
pub(in crate::runtime) use mcp::{
    MCP_TABLE_COLUMN_SPACING, MCP_TABLE_COLUMNS, mcp_panel_title, mcp_table_visible_rows,
};
#[cfg(test)]
pub(crate) use mcp_details::mcp_details_rows;
#[cfg(test)]
pub(in crate::runtime) use palette::COMMAND_PALETTE_HIGHLIGHT_SYMBOL;
pub(in crate::runtime) use palette::{
    COMMAND_PALETTE_COLUMN_SPACING, COMMAND_PALETTE_COLUMNS, command_palette_title,
    command_palette_visible_rows,
};
pub(in crate::runtime) use pickers::{
    AGENT_PICKER_EMPTY_STATE_MESSAGE, MODEL_PICKER_EMPTY_STATE_MESSAGE,
    REASONING_PICKER_EMPTY_STATE_MESSAGE, THEME_PICKER_EMPTY_STATE_MESSAGE,
};
#[cfg(test)]
pub(crate) use plugins::plugins_panel_controls_line;
pub(in crate::runtime) use plugins::{
    PLUGINS_TABLE_COLUMN_SPACING, PLUGINS_TABLE_COLUMNS, plugins_panel_title,
    plugins_table_visible_rows,
};
pub(in crate::runtime) use scroll::{
    help_panel_max_scroll, scroll_panel_cue_row, scroll_panel_title,
};
pub(in crate::runtime) use support::{
    PANEL_DETAILS_MAX_ROWS, PICKER_FOOTER_MAX_ROWS, details_inner_height_for_rows,
    picker_action_keys, picker_hint_line, picker_inner_height_for_rows, picker_query_hint_line,
    picker_query_line, popup_title, slice_line_spans, wrap_panel_lines,
};
pub(crate) use support::{
    PICKER_HIGHLIGHT_SYMBOL, details_height_for_inner_height,
    picker_details_height_for_inner_height, wrap_at_ascii_spaces,
};
#[cfg(test)]
pub(crate) use tools::tools_panel_controls_line;
pub(in crate::runtime) use tools::{
    TOOLS_TABLE_COLUMN_SPACING, TOOLS_TABLE_COLUMNS, tools_panel_title, tools_table_visible_rows,
};

// endregion: --- Modules
