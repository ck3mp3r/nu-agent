//! The `/tools` panel's goldens and its fold: the panel's table, the highlighted tool's
//! details, the words the rows derive from the kernel enum and bool, and the read-only
//! panel's keys.

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_render::catalog::panel::{
    TOOLS_ACTION_ALLOW, TOOLS_ACTION_ASK, TOOLS_ACTION_DENY, TOOLS_EMPTY_STATE,
    TOOLS_VISIBLE_HIDDEN, TOOLS_VISIBLE_SHOWN,
};

use crate::tty_loop::LoopPaint;
use crate::tty_loop::effect::Effect;
use crate::tty_loop::model::{LoopModel, Overlay, PanelData, PanelState};
use crate::tty_loop::msg::{LoopKey, LoopMsg};
use crate::tty_loop::paint::display_width;
use crate::tty_loop::test::support::{key, model, type_text};
use crate::tty_loop::view::view_panel;
use crate::view::TtyView;

use super::super::support::plain;
use super::support::{
    highlight, query_head, tools_head, tools_header, tools_row_marked, tools_width,
};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One tool row as the snapshot delivered it.
fn tool(name: &str, action: ToolPermissionAction, visible: bool) -> ToolPermissionRow {
    ToolPermissionRow {
        name: name.to_string(),
        action,
        visible,
    }
}

/// Three tools: one allowed and shown, one that asks, and one denied and hidden.
fn tools() -> Vec<ToolPermissionRow> {
    vec![
        tool("read", ToolPermissionAction::Allow, true),
        tool("bash", ToolPermissionAction::Ask, true),
        tool("write", ToolPermissionAction::Deny, false),
    ]
}

/// One panel paint over `rows`: the drawer reads the filtered list the panel hands it,
/// the filter its head names, and the row its marker covers.
fn panel(
    rows: &[ToolPermissionRow],
    filter: &str,
    selected: Option<usize>,
    width: usize,
    paint: &LoopPaint,
) -> Vec<String> {
    let rows: Vec<&ToolPermissionRow> = rows.iter().collect();
    rows.panel_rows(filter, selected, width, paint)
}

/// The open panel of `model`.
fn open(model: &LoopModel) -> Result<&PanelState> {
    match model.overlay() {
        Some(Overlay::Panel(panel)) => Ok(panel),
        _ => Err("the tools panel should be open".into()),
    }
}

// endregion:    --- Fixtures

/// WHEN the posting folds, THEN the fold opens the Tools panel carrying the rows it
/// posted, verbatim, with no effect and the first row under the marker.
#[test]
fn test_panel_tools_folds_opens_the_panel() -> Result<()> {
    // -- Setup & Fixtures
    let rows = tools();
    let mut model = model();

    // -- Exec
    let effect = model.update(LoopMsg::ToolsBlock(rows.clone()));

    // -- Check
    assert_eq!(effect, Effect::None);
    assert_eq!(
        open(&model)?.data(),
        &PanelData::Tools(rows),
        "the panel holds the rows the posting carried, word for word"
    );
    assert_eq!(
        open(&model)?.selected(),
        Some(0),
        "the panel opens on its first row"
    );
    Ok(())
}

/// WHEN the panel paints, THEN it is its table: the title with its controls line, the
/// column names, one row per tool with the highlighted one marked, and the highlighted
/// tool's details under a blank row.
#[test]
fn test_panel_tools_rows_paint() -> Result<()> {
    // -- Exec
    let rows = panel(&tools(), "", Some(0), tools_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows,
        vec![
            tools_head(),
            tools_header(),
            tools_row_marked(highlight(), "read", "allow", "shown"),
            tools_row_marked("  ", "bash", "ask", "shown"),
            tools_row_marked("  ", "write", "deny", "hidden"),
            String::new(),
            "Tool: read (allow, shown)".to_string(),
        ]
    );
    Ok(())
}

/// WHEN the highlight moves, THEN the marker and the details follow it: the panel reads
/// the row the press would apply, never the first row of the table.
#[test]
fn test_panel_tools_rows_paint_details_follow_the_highlight() -> Result<()> {
    // -- Exec
    let rows = panel(&tools(), "", Some(1), tools_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(rows[2], tools_row_marked("  ", "read", "allow", "shown"));
    assert_eq!(
        rows[3],
        tools_row_marked(highlight(), "bash", "ask", "shown")
    );
    assert_eq!(
        rows.last().map(String::as_str),
        Some("Tool: bash (ask, shown)"),
        "the details name the highlighted tool: {rows:?}"
    );
    Ok(())
}

/// WHEN the row carries an action and a visibility, THEN the block derives the shared
/// word for each at cell-build time: each row prints the word of its own pair and no
/// other.
#[test]
fn test_panel_tools_words_derived_from_the_row() -> Result<()> {
    // -- Exec
    let rows = panel(&tools(), "", None, tools_width(), &LoopPaint::default());

    // -- Check: one row per tool, each with its own action word and visibility word.
    let pairs = [
        (2, TOOLS_ACTION_ALLOW, TOOLS_VISIBLE_SHOWN),
        (3, TOOLS_ACTION_ASK, TOOLS_VISIBLE_SHOWN),
        (4, TOOLS_ACTION_DENY, TOOLS_VISIBLE_HIDDEN),
    ];
    for (index, action, visible) in pairs {
        let row = plain(&rows[index]);
        assert!(row.contains(action), "row {index} prints {action}: {row:?}");
        assert!(
            row.contains(visible),
            "row {index} prints {visible}: {row:?}"
        );
        for other in [TOOLS_ACTION_ALLOW, TOOLS_ACTION_ASK, TOOLS_ACTION_DENY] {
            if other != action {
                assert!(
                    !row.contains(other),
                    "row {index} prints no other action word: {row:?}"
                );
            }
        }
        let opposite = if visible == TOOLS_VISIBLE_SHOWN {
            TOOLS_VISIBLE_HIDDEN
        } else {
            TOOLS_VISIBLE_SHOWN
        };
        assert!(
            !row.contains(opposite),
            "row {index} prints no other visibility word: {row:?}"
        );
    }
    Ok(())
}

/// WHEN a row is denied and hidden, THEN the block paints it like any other row, with
/// the constant words the shared vocabulary names for the pair.
#[test]
fn test_panel_tools_denied_row() -> Result<()> {
    // -- Setup & Fixtures
    let rows = [tool("write", ToolPermissionAction::Deny, false)];

    // -- Exec
    let painted = panel(&rows, "", Some(0), tools_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        painted,
        vec![
            tools_head(),
            tools_header(),
            tools_row_marked(
                highlight(),
                "write",
                TOOLS_ACTION_DENY,
                TOOLS_VISIBLE_HIDDEN
            ),
            String::new(),
            format!("Tool: write ({TOOLS_ACTION_DENY}, {TOOLS_VISIBLE_HIDDEN})"),
        ]
    );
    Ok(())
}

/// WHEN the paint width cannot hold every column's floor, THEN the table drops the
/// permission's column first and the visibility's after it, and no row reaches past the
/// paint width at any width the surface may be given.
#[test]
fn test_panel_tools_name_only_fallback() -> Result<()> {
    // -- Exec: a width that holds the name's floor and the visibility's, not the permission's.
    let narrow = panel(&tools(), "", Some(0), 30, &LoopPaint::default());

    // -- Check
    let header = plain(&narrow[1]);
    let header = header.trim_start();
    assert!(
        header.starts_with("Tool") && header.ends_with("Visible"),
        "the visibility's column outlives the permission's: {header:?}"
    );
    assert!(
        !header.contains("Permission"),
        "the permission's column is the one the narrow table drops: {header:?}"
    );

    // -- Exec: a width too narrow for the visibility's column too.
    let narrowest = panel(&tools(), "", Some(0), 14, &LoopPaint::default());

    // -- Check: the table names the tool alone.
    assert_eq!(
        plain(&narrowest[1]).trim_start(),
        "Tool",
        "the name's column is the last to stand: {narrowest:?}"
    );
    assert_eq!(
        plain(&narrowest[2]).trim_start(),
        "❯ read",
        "the name alone names the row: {narrowest:?}"
    );

    // -- Exec & Check: every row fits at every width the surface may be given.
    for width in 20..=120 {
        let rows = panel(&tools(), "", Some(0), width, &LoopPaint::default());
        assert!(
            rows.iter().all(|row| display_width(row) <= width),
            "every row fits {width} columns: {rows:?}"
        );
    }
    Ok(())
}

/// WHEN the snapshot holds no row, THEN the block paints the head, the column names, and
/// the words the panel says instead of a table.
#[test]
fn test_panel_tools_empty() -> Result<()> {
    // -- Exec
    let rows = panel(&[], "", None, tools_width(), &LoopPaint::default());

    // -- Check
    assert_eq!(
        rows,
        vec![tools_head(), tools_header(), TOOLS_EMPTY_STATE.to_string()]
    );
    Ok(())
}

/// WHEN a filter narrows the table, THEN the panel shows the matching rows only and the
/// head states the query; WHEN no name matches, THEN no row wears the marker.
#[test]
fn test_panel_tools_filter() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::ToolsBlock(tools()));
    let columns = u16::try_from(tools_width())?;

    // -- Exec: a query that names the second tool.
    type_text(&mut model, "bas");

    // -- Check: one row survives, the marker covers it, and the head states the query.
    {
        let panel = open(&model)?;
        let names: Vec<&str> = panel
            .visible_tools()
            .iter()
            .map(|row| row.name.as_str())
            .collect();
        assert_eq!(names, vec!["bash"], "one row survives the filter");
        assert_eq!(
            panel.selected(),
            Some(0),
            "the marker covers the surviving row"
        );
        let painted = view_panel(panel, &model, columns, &LoopPaint::default());
        assert_eq!(painted[0], query_head("bas"));
        assert_eq!(
            painted[2],
            tools_row_marked(highlight(), "bash", "ask", "shown")
        );
    }

    // -- Exec: a query that names no tool.
    type_text(&mut model, "zz");

    // -- Check: no row survives, and no row wears the marker.
    let panel = open(&model)?;
    assert!(
        panel.visible_tools().is_empty(),
        "no row survives the filter"
    );
    assert_eq!(
        panel.selected(),
        None,
        "an empty table covers no row with the marker"
    );
    let painted = view_panel(panel, &model, columns, &LoopPaint::default());
    assert_eq!(painted[0], query_head("baszz"));
    assert!(
        painted.iter().all(|row| !row.contains('\u{276f}')),
        "no row wears the marker: {painted:?}"
    );
    Ok(())
}

/// WHEN `Enter` or `Space` arrives with the Tools panel open, THEN the press is no
/// press: the panel is read-only, so nothing in it may change and no toggle leaves it.
#[test]
fn test_panel_tools_enter_no_press() -> Result<()> {
    // -- Setup & Fixtures
    let mut model = model();
    model.update(LoopMsg::ToolsBlock(tools()));

    // -- Exec & Check: the action keys answer no effect and no filter character.
    assert_eq!(key(&mut model, LoopKey::Enter), Effect::None);
    assert_eq!(key(&mut model, LoopKey::Char(' ')), Effect::None);
    assert_eq!(
        open(&model)?.filter(),
        "",
        "the action key is no character of the filter"
    );

    // -- Exec & Check: the highlight still moves over the rows.
    key(&mut model, LoopKey::Down);
    assert_eq!(
        open(&model)?.selected(),
        Some(1),
        "the highlight reaches the second row"
    );
    Ok(())
}
