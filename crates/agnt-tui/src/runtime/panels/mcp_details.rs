use agnt_render::catalog::panel::MCP_DETAILS_CUT_MARKER;
use ratatui::text::Line;

use crate::{runtime::panels::wrap_at_ascii_spaces, state::McpSkillsState};

// region:    --- Types

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::runtime) struct McpSelectedDetails {
    pub(in crate::runtime) server_line: String,
    pub(in crate::runtime) error_line: String,
    pub(in crate::runtime) tools_line: String,
    pub(in crate::runtime) tool_names: Vec<String>,
    pub(in crate::runtime) compact_single_line: String,
    /// The failure reason this server carries, when it has one: the details cut
    /// marks this line, never the server row or the tools.
    pub(in crate::runtime) reason: Option<String>,
}

// endregion: --- Types

// region:    --- Functions

impl McpSkillsState {
    /// The selected server's details as data: its identity row, its failure
    /// reason when it carries one, and the tools the server makes visible.
    pub(in crate::runtime) fn selected_details(&self) -> Option<McpSelectedDetails> {
        let server = self.selected_mcp_server()?;
        let reason = self
            .failed_mcp_servers_with_reasons()
            .into_iter()
            .find(|(name, _)| *name == server.name.as_str())
            .and_then(|(_, reason)| reason)
            .map(str::trim)
            .filter(|reason| !reason.is_empty());
        let mut tool_names = self.mcp_visible_tool_names_for_server_name(server.name.as_str());
        tool_names.sort();
        tool_names.dedup();
        let tools_line = if tool_names.is_empty() {
            "Tools: None".to_string()
        } else {
            format!("Tools: {}", tool_names.join(", "))
        };
        let server_line = format!("Server: {} ({})", server.name, server.state.label());
        let reason = reason.map(str::to_string);
        Some(McpSelectedDetails {
            compact_single_line: format!(
                "{} · {server_line}",
                match &reason {
                    Some(full) => format!("Error: {full}"),
                    None => "Error: None".to_string(),
                }
            ),
            server_line,
            tools_line,
            tool_names,
            error_line: match &reason {
                Some(full) => format!("Error: {full}"),
                None => "Error: None".to_string(),
            },
            reason,
        })
    }

    /// The landed details ladder at the pane's height and width.
    pub(in crate::runtime) fn selected_details_lines(
        &self,
        details_height: u16,
        details_width: u16,
    ) -> Vec<Line<'static>> {
        let Some(details) = self.selected_details() else {
            return Vec::new();
        };
        details.lines(details_height, details_width)
    }

    /// The index of the landed details line that carries the selected server's
    /// failure reason, when it carries one: the ladder marks a cut reason, never
    /// a cut server row or a cut tool list.
    pub(in crate::runtime) fn details_reason_line(&self, details_height: u16) -> Option<usize> {
        let details = self.selected_details()?;
        details.reason.as_ref()?;
        Some(usize::from(details_height > 1))
    }

    /// The rows the MCP details pane paints: the landed ladder wrapped and cut
    /// to the pane, with the marker standing in for a failure reason the cut
    /// dropped. One owner method composes the whole ladder, so what the pane
    /// measures and what it paints cannot drift apart.
    pub(crate) fn painted_details_rows(
        &self,
        details_height: u16,
        details_width: u16,
    ) -> Vec<Line<'static>> {
        let reason_line = self.details_reason_line(details_height);
        let lines = self.selected_details_lines(details_height, details_width);
        mcp_details_rows(&lines, details_width, details_height, reason_line)
    }
}

impl McpSelectedDetails {
    /// The details ladder at the pane's height and width: one compact row at a
    /// height of one, the identity pair at two, and the full stack above that.
    fn lines(&self, details_height: u16, details_width: u16) -> Vec<Line<'static>> {
        match details_height {
            0 => Vec::new(),
            1 => vec![Line::from(self.compact_single_line.clone())],
            2 => vec![
                Line::from(self.server_line.clone()),
                Line::from(self.error_line.clone()),
            ],
            _ => {
                let mut lines = vec![
                    Line::from(self.server_line.clone()),
                    Line::from(self.error_line.clone()),
                ];
                if self.tool_names.is_empty() {
                    lines.push(Line::from("Tools: None"));
                    lines.truncate(details_height as usize);
                    return lines;
                }

                let tool_line_budget = details_height.saturating_sub(2) as usize;
                if tool_line_budget == 0 {
                    return lines;
                }

                let wrapped_tools = mcp_tool_lines_wrapped(
                    &self.tool_names,
                    tool_line_budget,
                    details_width as usize,
                );
                lines.extend(wrapped_tools.into_iter().map(Line::from));

                lines.truncate(details_height as usize);
                lines
            }
        }
    }
}

pub(in crate::runtime) fn mcp_tool_lines_wrapped(
    tool_names: &[String],
    max_lines: usize,
    width: usize,
) -> Vec<String> {
    const PREFIX: &str = "Tools: ";
    let continuation_prefix = " ".repeat(PREFIX.chars().count());
    let content_width = width.saturating_sub(PREFIX.chars().count());

    if max_lines == 0 {
        return Vec::new();
    }

    if tool_names.is_empty() {
        return vec![format!("{PREFIX}None")];
    }

    let mut wrapped_groups: Vec<Vec<&str>> = Vec::new();
    for tool_name in tool_names {
        let tool_name = tool_name.as_str();
        if let Some(last) = wrapped_groups.last_mut() {
            let current_width = last.iter().map(|tool| tool.chars().count()).sum::<usize>()
                + (last.len().saturating_sub(1) * 2);
            let appended_width = current_width + 2 + tool_name.chars().count();
            if appended_width <= content_width || last.is_empty() {
                last.push(tool_name);
                continue;
            }
        }
        wrapped_groups.push(vec![tool_name]);
    }

    let mut lines: Vec<String> = Vec::new();
    if wrapped_groups.len() <= max_lines {
        for (idx, group) in wrapped_groups.into_iter().enumerate() {
            let prefix = if idx == 0 {
                PREFIX
            } else {
                continuation_prefix.as_str()
            };
            lines.push(format!("{prefix}{}", group.join(", ")));
        }
        return lines;
    }

    let leading_visible_lines = max_lines.saturating_sub(1);
    let mut visible_tool_count = 0usize;
    for (idx, group) in wrapped_groups
        .iter()
        .take(leading_visible_lines)
        .enumerate()
    {
        let prefix = if idx == 0 {
            PREFIX
        } else {
            continuation_prefix.as_str()
        };
        lines.push(format!("{prefix}{}", group.join(", ")));
        visible_tool_count = visible_tool_count.saturating_add(group.len());
    }

    let remaining = &tool_names[visible_tool_count.min(tool_names.len())..];
    let final_prefix = if lines.is_empty() {
        PREFIX
    } else {
        continuation_prefix.as_str()
    };

    let mut final_line = format!("+{} more", remaining.len());
    for visible in (0..remaining.len()).rev() {
        let hidden = remaining.len().saturating_sub(visible);
        if hidden == 0 {
            continue;
        }
        let candidate = if visible == 0 {
            format!("+{hidden} more")
        } else {
            format!("{}, +{hidden} more", remaining[..visible].join(", "))
        };
        if candidate.chars().count() <= content_width {
            final_line = candidate;
            break;
        }
    }

    lines.push(format!("{final_prefix}{final_line}"));
    lines.truncate(max_lines);
    lines
}

/// The rows the MCP details pane paints: each detail line wrapped to `width`
/// display columns and the whole stack cut to the ladder's `max_rows` budget.
/// Rendering these rows without `Paragraph`'s own wrap keeps measurement and
/// rendering in lockstep — the rows returned here are exactly the rows the pane
/// paints, so the details rect can be sized to them.
///
/// The cut is head-first: the head of the stack is what a reader needs, so the
/// first rows stay and the tail goes. When the rows the cut drops are part of
/// the failure reason, the last visible row becomes [`MCP_DETAILS_CUT_MARKER`]:
/// the reader sees the reason's head and is told the whole text is in the log.
pub(crate) fn mcp_details_rows(
    lines: &[Line<'static>],
    width: u16,
    max_rows: u16,
    reason_line: Option<usize>,
) -> Vec<Line<'static>> {
    let max_rows = usize::from(max_rows);
    let width_cells = usize::from(width);
    let mut rows: Vec<Line<'static>> = Vec::new();
    // How many rows the stack holds once the reason's line is wrapped: a cut
    // that stops short of this dropped some of the reason.
    let mut reason_rows_end = 0usize;
    for (index, line) in lines.iter().enumerate() {
        if rows.len() >= max_rows {
            break;
        }
        // A fitting line renders verbatim: the tool rows carry a continuation
        // indent the wrap would trim, and re-wrapping them buys nothing.
        if line.width() <= width_cells {
            rows.push(line.clone());
        } else {
            // An over-wide line is wrapped by hand so the leading indent (a tool
            // row's continuation offset) survives on every wrapped row and the body
            // wraps in the width left after it.
            let text = line.to_string();
            let indent_len = text
                .len()
                .saturating_sub(text.trim_start_matches(' ').len());
            let (indent, body) = text.split_at(indent_len);
            let body_width = width.saturating_sub(indent_len as u16);
            rows.extend(
                wrap_at_ascii_spaces(body, body_width)
                    .into_iter()
                    .map(|row| Line::from(format!("{indent}{row}"))),
            );
        }
        if reason_line == Some(index) {
            reason_rows_end = rows.len();
        }
    }
    if rows.len() > max_rows {
        rows.truncate(max_rows);
        if reason_rows_end > max_rows {
            rows.pop();
            rows.push(mcp_details_cut_marker_row(width));
        }
    }
    rows
}

// endregion: --- Functions

// region:    --- Support

/// The marker row, clipped to a pane too narrow to hold it whole: the row never
/// exceeds the pane it stands in.
fn mcp_details_cut_marker_row(width: u16) -> Line<'static> {
    let width = usize::from(width);
    if MCP_DETAILS_CUT_MARKER.chars().count() <= width {
        return Line::from(MCP_DETAILS_CUT_MARKER);
    }
    Line::from(
        MCP_DETAILS_CUT_MARKER
            .chars()
            .take(width)
            .collect::<String>(),
    )
}

// endregion: --- Support
