//! The `/mcp` panel: the MCPs table, the highlighted server's details, and the
//! controls line the panel carries — painted in the composer's place.
//!
//! A server is one row: its name, the tools it makes visible to the model, and the icon
//! its state settles as, in the state's own ink. The details are the panel's lines for the
//! highlighted server — the identity pair, the reason its connect gave or `Error: None`,
//! and the sorted tool list with the `+N more` cue when it does not fit. A reason the rows
//! cannot hold whole ends on the panel's cut marker, so the reader is told the rest is in
//! the log instead of reading a silent tail cut.
//!
//! The panel takes the keyboard while it is open, so the rows carry what the keys act on:
//! the highlighted row wears the panel's `❯` marker, the details follow the highlight, and
//! the head row swaps its controls line for the query line while a filter narrows the
//! table.

use agnt_render::catalog::panel::{
    MCP_CONTROLS_LINE, MCP_HEADER, MCP_ICON_CONNECTING, MCP_ICON_DISABLED, MCP_ICON_ENABLED,
    MCP_ICON_FAILED, MCP_STATE_CONNECTING, MCP_STATE_DISABLED, MCP_STATE_ENABLED, MCP_STATE_FAILED,
    MCP_TITLE,
};
use agnt_render::transcript::ir::{ContentLine, Span, StyleHint};
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::tty_loop::LoopPaint;
use crate::view::TtyView;

use super::table::{self, RowPlan};

// region:    --- Types

/// The name column's floor, as the TUI's table states it.
const NAME_MIN: usize = 18;

/// The `Visible tools` column's fixed length, as the TUI's table states it.
const VISIBLE_TOOLS: usize = 14;

/// The `Status` column's fixed length, as the TUI's table states it.
const STATUS: usize = 6;

/// The index of the details line a server's failure reason sits on: the identity
/// row stands above it.
const REASON_LINE: usize = 1;

// endregion: --- Types

// region:    --- TtyView

impl TtyView for [&McpServerLifecycle] {
    /// The `/mcp` panel: the panel's title with its controls line or the query line, the
    /// column names, one row per server with the highlighted one marked, and the
    /// highlighted server's details under them.
    fn panel_rows(
        &self,
        filter: &str,
        selected: Option<usize>,
        width: usize,
        paint: &LoopPaint,
    ) -> Vec<String> {
        let plan = plan(width.saturating_sub(table::MARKER_WIDTH));
        let mut rows = Vec::with_capacity(self.len() + 5);
        rows.push(painted(
            &table::head(MCP_TITLE, MCP_CONTROLS_LINE, filter, width),
            StyleHint::Muted,
            paint,
        ));
        rows.push(painted(
            &table::marked(&header(&plan), table::PLAIN),
            StyleHint::Muted,
            paint,
        ));
        rows.extend(self.iter().copied().enumerate().map(|(index, server)| {
            let marker = if selected == Some(index) {
                table::HIGHLIGHT
            } else {
                table::PLAIN
            };
            server_row(server, marker, &plan, paint)
        }));
        if let Some(server) = selected.and_then(|index| self.get(index).copied()) {
            rows.push(String::new());
            rows.extend(
                details(server, width)
                    .into_iter()
                    .map(|line| painted(&line, StyleHint::Normal, paint)),
            );
        }
        rows
    }
}

// endregion: --- TtyView

// region:    --- Support

/// The columns the table paints at `width`: the full three-column table when the
/// paint width holds every floor, the name and the icon when it loses the count's
/// column, and the name alone below that.
fn plan(width: usize) -> RowPlan {
    RowPlan::resolve(width, NAME_MIN, VISIBLE_TOOLS, STATUS)
        .unwrap_or_else(|| RowPlan::name_only(width))
}

/// The column names over the cells they name.
fn header(plan: &RowPlan) -> String {
    let mut cells = vec![table::cell(MCP_HEADER[0], plan.name)];
    if let Some(count) = plan.middle {
        cells.push(table::cell(MCP_HEADER[1], count));
    }
    if let Some(status) = plan.last {
        cells.push(table::cell(MCP_HEADER[2], status));
    }
    table::row(&cells)
}

/// One server's row: the name, the tools it makes visible, and the icon its state
/// settles as — the icon in the state's own ink, so a failed server reads apart
/// from a disabled one at a glance. The row opens on the marker the highlight gives it.
fn server_row(
    server: &McpServerLifecycle,
    marker: &str,
    plan: &RowPlan,
    paint: &LoopPaint,
) -> String {
    let (_, icon, ink) = state(server);
    let mut cells = vec![table::cell(&server.name, plan.name)];
    if let Some(count) = plan.middle {
        cells.push(table::cell(&server.visible_tool_count().to_string(), count));
    }
    if plan.last.is_none() {
        return painted(
            &table::marked(&table::row(&cells), marker),
            StyleHint::Normal,
            paint,
        );
    }
    let spans = vec![
        Span::normal(table::marked(&table::padded(&cells), marker)),
        Span::normal(" ".to_string()),
        Span::new(icon.to_string(), ink),
    ];
    ContentLine::from_spans(spans).styled_line(paint.use_color, &paint.theme)
}

/// The details the panel paints for one server: its identity pair, the reason its
/// connect gave, and the tools it makes visible — the list cut at the rows the pane
/// holds, with the dropped count in the cue and a dropped reason ended by the
/// marker that points at the log.
fn details(server: &McpServerLifecycle, width: usize) -> Vec<String> {
    let (word, _, _) = state(server);
    let lines = vec![
        format!("Server: {} ({word})", server.name),
        match server.failure_reason.as_deref() {
            Some(reason) => format!("Error: {reason}"),
            None => "Error: None".to_string(),
        },
    ];
    let mut rows = table::rows(&lines, width, table::DETAILS_MAX_ROWS, Some(REASON_LINE));
    let remaining = table::DETAILS_MAX_ROWS.saturating_sub(rows.len());
    rows.extend(table::tool_rows(
        &server.visible_tool_names,
        width,
        remaining,
    ));
    rows
}

/// The word a server's state reads as, the icon its row draws, and the ink the
/// icon wears: up, off, still connecting, or a connect that failed.
fn state(server: &McpServerLifecycle) -> (&'static str, &'static str, StyleHint) {
    match (server.enabled, server.connected, server.connecting) {
        (true, true, _) => (MCP_STATE_ENABLED, MCP_ICON_ENABLED, StyleHint::Success),
        (true, false, true) => (MCP_STATE_CONNECTING, MCP_ICON_CONNECTING, StyleHint::Muted),
        (true, false, false) => (MCP_STATE_FAILED, MCP_ICON_FAILED, StyleHint::Error),
        (false, _, _) => (MCP_STATE_DISABLED, MCP_ICON_DISABLED, StyleHint::Muted),
    }
}

/// One row painted in `hint`: the seam decides the bytes, and a colours-off paint
/// is the text alone.
fn painted(row: &str, hint: StyleHint, paint: &LoopPaint) -> String {
    ContentLine::single(row.to_string(), hint).styled_line(paint.use_color, &paint.theme)
}

// endregion: --- Support
