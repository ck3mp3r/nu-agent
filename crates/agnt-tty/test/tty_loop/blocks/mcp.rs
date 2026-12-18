//! The `/mcp` panel's goldens: the panel's table, the highlighted server's details, and
//! the states the icons and the reasons carry.

use agnt_render::catalog::panel::MCP_DETAILS_CUT_MARKER;
use agnt_runtime::tools::mcp::runtime::McpServerLifecycle;

use crate::tty_loop::LoopPaint;
use crate::tty_loop::paint::display_width;
use crate::view::TtyView;

use super::super::support::plain;
use super::support::{
    highlight, mcp_head, mcp_header, mcp_row_marked, mcp_width, painted, query_head, server,
    servers,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One panel paint over `servers`: the drawer reads the filtered list the panel hands it,
/// the filter its head names, and the row its marker covers.
fn panel(
    servers: &[McpServerLifecycle],
    filter: &str,
    selected: Option<usize>,
    width: usize,
    paint: &LoopPaint,
) -> Vec<String> {
    let rows: Vec<&McpServerLifecycle> = servers.iter().collect();
    rows.panel_rows(filter, selected, width, paint)
}

/// A child's spawn dump: one failure reason longer than the details hold.
fn long_reason() -> String {
    "failed to connect stdio MCP server: process exited with status 2 ".repeat(6)
}

// endregion:    --- Fixtures

/// WHEN `/mcp` paints, THEN the panel is its table: the title with the controls line it
/// carries, the column names, one row per server with its icon and its visible count, and
/// the highlighted server's details under a blank row.
#[test]
fn test_panel_mcp_paints_the_panel_table() -> Result<()> {
    // -- Exec
    let rows = panel(&servers(), "", Some(0), mcp_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows,
        vec![
            mcp_head(),
            mcp_header(),
            mcp_row_marked(highlight(), "playwright", "2", "\u{1f7e2}"),
            mcp_row_marked("  ", "notes", "0", "\u{1f534}"),
            mcp_row_marked("  ", "legacy", "0", "\u{26aa}"),
            String::new(),
            "Server: playwright (enabled)".to_string(),
            "Error: None".to_string(),
            "Tools: playwright__click, playwright__navigate".to_string(),
        ]
    );
    Ok(())
}

/// WHEN the highlight moves, THEN the details follow it: the panel reads the server the
/// press would apply, never the first row of the table.
#[test]
fn test_panel_mcp_details_follow_the_highlight() -> Result<()> {
    // -- Exec
    let rows = panel(&servers(), "", Some(1), mcp_width(), &LoopPaint::default());

    // -- Check: the marker sits on the second row and its details close the block.
    assert_eq!(
        rows[2],
        mcp_row_marked("  ", "playwright", "2", "\u{1f7e2}")
    );
    assert_eq!(
        rows[3],
        mcp_row_marked(highlight(), "notes", "0", "\u{1f534}")
    );
    assert_eq!(rows[6], "Server: notes (failed)");
    assert_eq!(rows[7], "Error: connect timed out");
    Ok(())
}

/// WHEN a filter narrows the table, THEN the head row states the query in place of the
/// controls line — the swap the panel's own title row makes.
#[test]
fn test_panel_mcp_states_the_filter_in_the_head() -> Result<()> {
    // -- Exec
    let rows = panel(
        &servers(),
        "play",
        Some(0),
        mcp_width(),
        &LoopPaint::default(),
    );

    // -- Check
    assert_eq!(rows[0], query_head("play"));
    assert_eq!(rows[1], mcp_header());
    Ok(())
}

/// WHEN no row survives the filter, THEN the panel paints its head and column names and no
/// row, and no details: an empty table is a fact, not a block that never opened.
#[test]
fn test_panel_mcp_paints_a_table_with_no_row() -> Result<()> {
    // -- Exec
    let servers: Vec<McpServerLifecycle> = Vec::new();
    let rows = panel(&servers, "", None, mcp_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(rows, vec![mcp_head(), mcp_header()]);
    Ok(())
}

/// WHEN the highlighted server failed, THEN its details read the reason instead of
/// `Error: None`, and a server with no visible tool says `Tools: None`.
#[test]
fn test_panel_mcp_details_read_the_reason_and_the_empty_tool_list() -> Result<()> {
    // -- Setup & Fixtures
    let servers = [server("notes", true, false, &[], Some("connect timed out"))];

    // -- Exec
    let rows = panel(&servers, "", Some(0), mcp_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows.last().map(String::as_str),
        Some("Tools: None"),
        "the details close on the tool list: {rows:?}"
    );
    assert_eq!(rows[3], "");
    assert_eq!(rows[4], "Server: notes (failed)");
    assert_eq!(rows[5], "Error: connect timed out");
    assert!(
        !rows.iter().any(|row| row == MCP_DETAILS_CUT_MARKER),
        "a reason the rows hold whole is not marked: {rows:?}"
    );
    Ok(())
}

/// WHEN a failure reason outruns the details rows, THEN the panel SHALL show the reason's
/// head and end on the cut marker, as the TUI's pane does — never a silent tail cut.
#[test]
fn test_panel_mcp_marks_a_reason_the_cut_dropped() -> Result<()> {
    // -- Setup & Fixtures
    let reason = long_reason();
    let servers = [server("k8s", true, false, &[], Some(reason.as_str()))];

    // -- Exec
    let rows = panel(&servers, "", Some(0), mcp_width(), &LoopPaint::default());

    // -- Check: the identity row and the head of the reason survive the cut, and the row
    // after them is the marker that points at the log.
    assert_eq!(rows[4], "Server: k8s (failed)");
    assert!(
        rows[5].starts_with("Error: failed to connect stdio MCP server:"),
        "the reason's head must show: {rows:?}"
    );
    assert_eq!(
        rows.last().map(String::as_str),
        Some(MCP_DETAILS_CUT_MARKER),
        "the cut reason is marked: {rows:?}"
    );
    Ok(())
}

/// WHEN the paint width is narrower than the marker, THEN the marker row SHALL be clipped
/// to that width: the row never reaches past the width it stands in.
#[test]
fn test_panel_mcp_clips_the_marker_to_the_paint_width() -> Result<()> {
    // -- Setup & Fixtures
    const WIDTH: usize = 12;
    let reason = long_reason();
    let servers = [server("k8s", true, false, &[], Some(reason.as_str()))];

    // -- Exec
    let rows = panel(&servers, "", Some(0), WIDTH, &LoopPaint::default());

    // -- Check
    let marker = rows.last().ok_or("should have a row")?;
    assert!(
        MCP_DETAILS_CUT_MARKER.starts_with(marker),
        "the clipped row is the marker's head: {marker:?}"
    );
    assert_eq!(display_width(marker), WIDTH, "the row fills the width");
    assert!(
        rows.iter().all(|row| display_width(row) <= WIDTH),
        "every row fits {WIDTH} columns: {rows:?}"
    );
    Ok(())
}

/// WHEN the tool list outruns the rows the details pane holds, THEN it ends on the
/// deterministic `+N more` cue naming what the cut dropped.
#[test]
fn test_panel_mcp_cues_the_tools_the_cut_dropped() -> Result<()> {
    // -- Setup & Fixtures
    let names = (0..20)
        .map(|index| format!("tool_{index:02}"))
        .collect::<Vec<_>>();
    let names = names.iter().map(String::as_str).collect::<Vec<_>>();
    let servers = [server("wide", true, true, &names, None)];

    // -- Exec
    let rows = panel(&servers, "", Some(0), 40, &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows.last().map(String::as_str),
        Some("       +11 more"),
        "the cue names what the pane could not hold: {rows:?}"
    );
    Ok(())
}

/// WHEN the surface may colour, THEN each state's icon wears its own ink and a state is
/// never drawn in another's; a surface that may not colour prints the bare icon.
#[test]
fn test_panel_mcp_paints_each_icon_in_its_own_ink() -> Result<()> {
    // -- Setup & Fixtures
    let quiet = LoopPaint::default();
    let coloured = painted();

    // -- Exec
    let plain_rows = panel(&servers(), "", Some(0), mcp_width(), &quiet);
    let coloured_rows = panel(&servers(), "", Some(0), mcp_width(), &coloured);

    // -- Check
    assert!(
        plain_rows.iter().all(|row| !row.contains('\x1b')),
        "a surface without colour prints no escape: {plain_rows:?}"
    );
    // Every ink a row wears, in paint order: the rows share the body ink and
    // each names its own state's, so the rows' ink sets differ where the states do.
    let inks: Vec<Vec<String>> = coloured_rows
        .iter()
        .skip(2)
        .take(3)
        .map(|row| {
            row.split('\u{1b}')
                .filter(|run| run.contains("38;2;"))
                .map(|run| run.chars().take_while(|ch| *ch != 'm').collect())
                .collect()
        })
        .collect();
    assert_eq!(inks.len(), 3, "one row per server: {coloured_rows:?}");
    assert!(
        inks[0] != inks[1] && inks[1] != inks[2] && inks[0] != inks[2],
        "each state wears its own ink: {inks:?}"
    );
    Ok(())
}

/// WHEN the paint width cannot hold the table's columns, THEN the panel drops the count's
/// column before the state's, and no row reaches past the paint width at any width the
/// surface may be given.
#[test]
fn test_panel_mcp_fits_every_paint_width() -> Result<()> {
    // -- Exec & Check
    for width in 20..=120 {
        let rows = panel(&servers(), "", Some(0), width, &LoopPaint::default());
        assert!(
            rows.iter().all(|row| display_width(row) <= width),
            "every row fits {width} columns: {rows:?}"
        );
    }

    // -- Check: the count's column drops before the state's.
    let narrow = panel(&servers(), "", Some(0), 30, &LoopPaint::default());
    let header = plain(&narrow[1]);
    let header = header.trim_start();
    assert!(
        header.starts_with("Name") && header.ends_with("Status"),
        "the icon's column outlives the count's: {header:?}"
    );
    assert!(
        !header.contains("Visible tools"),
        "the count's column is the one the narrow table drops: {header:?}"
    );
    Ok(())
}
