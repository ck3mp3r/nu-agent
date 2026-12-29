use ratatui::text::Line;

use crate::rendering::theme::TuiTheme;
use crate::state::{AppState, PickerPayload};
use crate::view::TuiView;

pub(crate) fn help_panel_max_scroll_for_test(lines: &[Line<'_>], viewport_height: u16) -> usize {
    crate::runtime::panels::help_panel_max_scroll(lines, viewport_height)
}

pub(crate) fn help_panel_overflow_cue_for_test(
    lines: &[Line<'_>],
    viewport_height: u16,
    scroll: usize,
) -> String {
    crate::runtime::panels::scroll_panel_cue_row(lines.len(), viewport_height, scroll, u16::MAX)
}

pub(crate) fn help_panel_visible_window_for_test<'a>(
    lines: &[Line<'a>],
    viewport_height: u16,
    scroll: usize,
) -> Vec<Line<'a>> {
    crate::runtime::panels_test::help_panel_visible_window(
        lines,
        scroll,
        viewport_height.max(1) as usize,
    )
}

/// Returns the effective (clamped) scroll offset that would be passed to
/// `render_scroll_text_panel` for the Help panel given a viewport inner size and
/// a requested scroll offset. The clamp uses `help_panel_max_scroll`, which
/// counts the lines the panel builder wrapped at the viewport width — the same
/// rows the render paints.
///
/// The Status and Skills panels share the clamp and the overflow cue: their
/// lines are wrapped at the same viewport width, so their titles report true
/// ranges.
pub(crate) fn help_panel_scroll_offset_for_test(
    viewport_height: u16,
    viewport_width: u16,
    requested_scroll: usize,
) -> usize {
    let (_title, lines) =
        crate::rendering::theme::TuiTheme::default().help_panel_lines(viewport_width);
    requested_scroll.min(crate::runtime::panels::help_panel_max_scroll(
        &lines,
        viewport_height,
    ))
}

pub(crate) fn status_panel_scroll_offset_for_test(
    state: &AppState,
    viewport_height: u16,
    viewport_width: u16,
    requested_scroll: usize,
) -> usize {
    let (_title, lines) = state.status_panel_lines(viewport_width, &TuiTheme::default());
    requested_scroll.min(crate::runtime::panels::help_panel_max_scroll(
        &lines,
        viewport_height,
    ))
}

pub(crate) fn skills_panel_scroll_offset_for_test(
    state: &AppState,
    viewport_height: u16,
    viewport_width: u16,
    requested_scroll: usize,
) -> usize {
    let (_title, lines) = state
        .status
        .mcp
        .skills_panel_lines(viewport_width, &TuiTheme::default());
    requested_scroll.min(crate::runtime::panels::help_panel_max_scroll(
        &lines,
        viewport_height,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpTableModelForTest {
    pub controls_line: String,
    pub columns: Vec<String>,
    pub rows: Vec<[String; 3]>,
    pub selected: Option<usize>,
    pub overflow_cue: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct McpSelectedDetailsForTest {
    pub server_line: String,
    pub error_line: String,
    pub tools_line: String,
}

pub(crate) fn mcp_selected_details_for_test(state: &AppState) -> Option<McpSelectedDetailsForTest> {
    state
        .status
        .mcp
        .selected_details()
        .map(|details| McpSelectedDetailsForTest {
            server_line: details.server_line,
            error_line: details.error_line,
            tools_line: details.tools_line,
        })
}

pub(crate) fn mcp_selected_details_lines_for_test(
    state: &AppState,
    details_height: u16,
    details_width: u16,
) -> Vec<String> {
    state
        .status
        .mcp
        .selected_details_lines(details_height, details_width)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

pub(crate) fn mcp_painted_details_rows_for_test(
    state: &AppState,
    details_height: u16,
    details_width: u16,
) -> Vec<String> {
    state
        .status
        .mcp
        .painted_details_rows(details_height, details_width)
        .into_iter()
        .map(|row| row.to_string())
        .collect()
}

pub(crate) fn mcp_table_model_for_test(
    state: &AppState,
    table_width: u16,
    table_height: u16,
) -> McpTableModelForTest {
    let model = state.status.mcp.mcp_table_model(table_width, table_height);
    McpTableModelForTest {
        controls_line: model.controls_line,
        columns: model.columns,
        rows: model.rows,
        selected: model.selected,
        overflow_cue: model.overflow_cue,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginsTableModelForTest {
    pub controls_line: String,
    pub columns: Vec<String>,
    /// One row per visible plugin: the three cells, and whether the host
    /// skipped the plugin the row names.
    pub rows: Vec<([String; 3], bool)>,
    pub selected: Option<usize>,
    pub overflow_cue: Option<String>,
}

pub(crate) fn plugins_table_model_for_test(
    state: &AppState,
    table_width: u16,
    table_height: u16,
) -> PluginsTableModelForTest {
    let model = state
        .status
        .plugin
        .plugins_table_model(table_width, table_height);
    PluginsTableModelForTest {
        controls_line: model.controls_line,
        columns: model.columns,
        rows: model
            .rows
            .into_iter()
            .map(|row| {
                (
                    row.cells,
                    row.state == crate::state::PluginRowState::Skipped,
                )
            })
            .collect(),
        selected: model.selected,
        overflow_cue: model.overflow_cue,
    }
}

pub(crate) fn plugins_selected_details_lines_for_test(state: &AppState) -> Vec<String> {
    state
        .status
        .plugin
        .selected_details_lines()
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

pub(crate) fn plugins_painted_details_rows_for_test(
    state: &AppState,
    details_height: u16,
    details_width: u16,
) -> Vec<String> {
    state
        .status
        .plugin
        .painted_details_rows(details_height, details_width)
        .into_iter()
        .map(|row| row.to_string())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolsTableModelForTest {
    pub controls_line: String,
    pub columns: Vec<String>,
    pub rows: Vec<[String; 3]>,
    pub selected: Option<usize>,
    pub overflow_cue: Option<String>,
}

pub(crate) fn tools_table_model_for_test(
    state: &AppState,
    table_width: u16,
    table_height: u16,
) -> ToolsTableModelForTest {
    let model = state
        .status
        .tools
        .tools_table_model(table_width, table_height);
    ToolsTableModelForTest {
        controls_line: model.controls_line,
        columns: model.columns,
        rows: model.rows,
        selected: model.selected,
        overflow_cue: model.overflow_cue,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandPaletteTableModelForTest {
    pub query_line: String,
    pub columns: Vec<String>,
    pub rows: Vec<[String; 3]>,
    pub selected: Option<usize>,
    pub overflow_cue: Option<String>,
}

pub(crate) fn command_palette_table_model_for_test(
    state: &AppState,
    table_width: u16,
    popup_height: u16,
) -> CommandPaletteTableModelForTest {
    let model = state
        .picker
        .command_palette_table_model(table_width, popup_height);
    CommandPaletteTableModelForTest {
        query_line: model.query_line,
        columns: model.columns,
        rows: model.rows,
        selected: model.selected,
        overflow_cue: model.overflow_cue,
    }
}

pub(crate) fn inline_slash_lines_for_test(state: &AppState, popup_width: u16) -> Vec<String> {
    state
        .inline_slash_lines(&crate::rendering::theme::TuiTheme::default(), popup_width)
        .into_iter()
        .map(|line| line.to_string())
        .collect()
}

pub(crate) fn compact_status_line_for_test(
    active_model_identity: &str,
    now_millis: Option<u128>,
) -> Line<'static> {
    crate::runtime::status::test::compact_status_line(
        active_model_identity,
        None,
        now_millis,
        120,
        &crate::rendering::theme::TuiTheme::default(),
    )
}

pub(crate) fn lane_2_status_line_for_test(state: &AppState, width: usize) -> Line<'static> {
    crate::runtime::status::test::lane_2_status_line(
        state,
        width,
        &crate::rendering::theme::TuiTheme::default(),
    )
}

pub(crate) fn status_left_content_for_test(
    model: &str,
    busy_millis: Option<u128>,
    state: &mut AppState,
    width: usize,
) -> Line<'static> {
    state.status.identity.active_model = agnt_kernel::ActiveModel::new(model);
    state.status_left_content(
        busy_millis,
        &crate::rendering::theme::TuiTheme::default(),
        width,
    )
}

pub(crate) fn status_right_content_for_test(
    repo_branch: Option<&str>,
    cwd: Option<&std::path::Path>,
) -> Option<Line<'static>> {
    crate::runtime::status::status_right_content(
        repo_branch,
        cwd,
        &crate::rendering::theme::TuiTheme::default(),
    )
}

pub(crate) fn status_lines_for_test(
    state: &mut AppState,
    active_model_identity: &str,
) -> Vec<String> {
    state.status.identity.active_model = agnt_kernel::ActiveModel::new(active_model_identity);
    let (_title, lines) = state.status_panel_lines(200, &TuiTheme::default());
    lines.iter().map(|line| line.to_string()).collect()
}

/// The widest label cell the Status panel's rows carry: `LLM-visible MCP tools`.
const STATUS_LABEL_COLUMN_FOR_TEST: usize = 21;

/// The column every Status value starts at: the label column plus one gap.
const STATUS_VALUE_COLUMN_FOR_TEST: usize = 22;

/// The value text of the Status panel row whose label column carries `label`.
pub(crate) fn status_row_value_for_test(lines: &[String], label: &str) -> Option<String> {
    let line = lines.iter().find(|line| line.starts_with(label))?;
    line.get(STATUS_VALUE_COLUMN_FOR_TEST..).map(str::to_string)
}

/// The label cell of the Status panel row carrying `label`, trimmed — the label
/// and the note beside it.
pub(crate) fn status_row_label_for_test(lines: &[String], label: &str) -> Option<String> {
    let line = lines.iter().find(|line| line.starts_with(label))?;
    line.get(..STATUS_LABEL_COLUMN_FOR_TEST)
        .map(|cell| cell.trim_end().to_string())
}

/// The value rows a Status fact paints: the row carrying `label` and every
/// continuation row under it, each trimmed to its value text.
pub(crate) fn status_fact_rows_for_test(lines: &[String], label: &str) -> Vec<String> {
    let Some(start) = lines.iter().position(|line| line.starts_with(label)) else {
        return Vec::new();
    };
    let mut rows = vec![lines[start][label.len()..].trim_start().to_string()];
    for line in &lines[start + 1..] {
        if !line.starts_with(' ') {
            break;
        }
        rows.push(line.trim_start().to_string());
    }
    rows
}

pub(crate) fn cursor_style_for_test(
    mode: crate::state::InputMode,
) -> crossterm::cursor::SetCursorStyle {
    mode.cursor_style()
}

pub(crate) fn status_indicator_for_test(now_millis: Option<u128>) -> &'static str {
    crate::runtime::status::test::status_indicator_for_test(now_millis)
}

pub(crate) fn input_prompt_prefix(mode: crate::state::InputMode) -> &'static str {
    match mode {
        crate::state::InputMode::Insert => "❯ ",
        crate::state::InputMode::Normal | crate::state::InputMode::Visual => "❮ ",
    }
}

/// The rows an empty input paints: the mode indicator alone on its one visual
/// row.
pub(crate) fn input_rows_with_prompt_for_test(state: &AppState) -> Vec<String> {
    vec![input_prompt_prefix(state.input.mode).to_string()]
}

pub(crate) fn model_picker_row_cells_for_test(state: &AppState) -> Vec<Vec<String>> {
    let Some(picker_state) = state.picker.active_state() else {
        return Vec::new();
    };
    picker_state
        .filtered()
        .iter()
        .map(|opt| {
            let (identity, configured, context_window, cost) = match &opt.payload {
                PickerPayload::Model {
                    identity,
                    configured,
                    context_window,
                    cost,
                    ..
                } => (identity.clone(), *configured, *context_window, *cost),
                _ => (String::new(), false, None, None),
            };
            let active = if opt.id == state.status.identity.active_model.model {
                "*"
            } else {
                ""
            };
            let configured = if configured { "◆" } else { "" };
            let context_cell = context_window
                .map(|n| format!("{}k", n / 1000))
                .unwrap_or_default();
            vec![
                identity,
                context_cell,
                cost.map(|price| price.price_cell()).unwrap_or_default(),
                active.to_string(),
                configured.to_string(),
            ]
        })
        .collect()
}

pub(crate) fn agent_picker_row_cells_for_test(state: &AppState) -> Vec<Vec<String>> {
    let Some(picker_state) = state.picker.active_state() else {
        return Vec::new();
    };
    picker_state
        .filtered()
        .iter()
        .map(|opt| {
            let (name, description) = match &opt.payload {
                PickerPayload::Agent { name, description } => (name.clone(), description.clone()),
                _ => (String::new(), None),
            };
            let active = if Some(opt.id.as_str())
                == state.status.identity.active_agent_identity.as_deref()
            {
                "*"
            } else {
                ""
            };
            vec![name, description.unwrap_or_default(), active.to_string()]
        })
        .collect()
}
