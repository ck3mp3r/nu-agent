//! The tools panel's shared words and its launcher row: the vocabulary both
//! surfaces draw the panel from.

use crate::catalog::panel::{
    TOOLS_ACTION_ALLOW, TOOLS_ACTION_ASK, TOOLS_ACTION_DENY, TOOLS_CONTROLS_LINE,
    TOOLS_EMPTY_STATE, TOOLS_HEADER, TOOLS_TITLE, TOOLS_VISIBLE_HIDDEN, TOOLS_VISIBLE_SHOWN,
};
use crate::catalog::picker::LAUNCHER_ROWS;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the tools panel words are read, THEN the title, the header, the controls
/// line, and the empty state are the shared words both surfaces print.
#[test]
fn test_catalog_panel_tools_panel_words() -> Result<()> {
    // -- Setup & Fixtures
    let title = TOOLS_TITLE;
    let header = TOOLS_HEADER;
    let controls = TOOLS_CONTROLS_LINE;
    let empty = TOOLS_EMPTY_STATE;

    // -- Check
    assert_eq!(title, "Tools");
    assert_eq!(header, ["Tool", "Permission", "Visible"]);
    assert_eq!(controls, "↑/↓ select · type to filter · Esc close");
    assert_eq!(empty, "No tools available on the active persona's surface.");
    Ok(())
}

/// WHEN the tools panel permission words are read, THEN each action carries its own
/// lowercase word.
#[test]
fn test_catalog_panel_tools_action_words() -> Result<()> {
    // -- Setup & Fixtures
    let allow = TOOLS_ACTION_ALLOW;
    let ask = TOOLS_ACTION_ASK;
    let deny = TOOLS_ACTION_DENY;

    // -- Check
    assert_eq!(allow, "allow");
    assert_eq!(ask, "ask");
    assert_eq!(deny, "deny");
    Ok(())
}

/// WHEN the tools panel visibility words are read, THEN each cell value carries its
/// own lowercase word.
#[test]
fn test_catalog_panel_tools_visibility_words() -> Result<()> {
    // -- Setup & Fixtures
    let shown = TOOLS_VISIBLE_SHOWN;
    let hidden = TOOLS_VISIBLE_HIDDEN;

    // -- Check
    assert_eq!(shown, "shown");
    assert_eq!(hidden, "hidden");
    Ok(())
}

/// WHEN the launcher rows are read, THEN the row at position 9 is the Tools row and
/// no row sits after it.
#[test]
fn test_catalog_picker_launcher_rows_tools_appended() -> Result<()> {
    // -- Setup & Fixtures
    let rows = LAUNCHER_ROWS.as_slice();

    // -- Exec
    let tools = rows.get(9).ok_or("the launcher should hold a tenth row")?;

    // -- Check
    assert_eq!(rows.len(), 10, "the tools row is the last one");
    assert_eq!(tools.label, "Tools");
    assert_eq!(
        tools.summary,
        "Show the active persona's tools and permissions"
    );
    Ok(())
}

/// WHEN the launcher rows are read, THEN the first nine keep their order and words:
/// appending the tools row shifts no position a surface already answers.
#[test]
fn test_catalog_picker_launcher_rows_order_stable() -> Result<()> {
    // -- Setup & Fixtures
    let expected = [
        ("Help", "View key help"),
        ("Status", "View runtime status"),
        ("MCPs", "Enable or disable MCP servers"),
        ("Skills", "List available skills"),
        ("Plugins", "List loaded and skipped plugins"),
        ("Models", "Switch the active model"),
        ("Agents", "Switch the active agent"),
        ("Sessions", "Switch to an existing session"),
        ("Theme", "Change the color theme"),
    ];

    // -- Exec
    let rows = LAUNCHER_ROWS.as_slice();

    // -- Check
    for (position, (label, summary)) in expected.iter().enumerate() {
        let row = rows
            .get(position)
            .ok_or("the launcher should hold its nine original rows")?;
        assert_eq!(row.label, *label, "row {position} keeps its label");
        assert_eq!(row.summary, *summary, "row {position} keeps its summary");
    }
    Ok(())
}
