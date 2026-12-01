//! The docs contract for the plugin page's Capability names table.
//!
//! The table is the user's list of capability names a manifest may declare. It
//! drifted from `PluginCapability` once, so this test reads the kernel's own
//! wire-name table and the page, and holds the two together.

use std::path::Path;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The kernel's own source: the wire-name table the docs mirror.
const KERNEL_SOURCE: &str = include_str!("../../../agnt-kernel/src/plugin.rs");

/// The docs page that carries the Capability names table.
const DOCS_PAGE: &str = "docs/content/docs/user/plugins.md";

/// The heading that opens the table's section.
const TABLE_HEADING: &str = "### Capability names";

/// The `tool` row's command cell: a `tool` capability names no single command.
const TOOL_COMMAND: &str = "one command per declared tool name";

/// One row of the table: a capability name and the command it makes the host call.
struct Row {
    capability: String,
    command: String,
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the Capability names table is read, THE table SHALL list every
/// `PluginCapability` once, in declaration order.
#[test]
fn test_plugin_docs_capability_table_lists_every_capability() -> Result<()> {
    // -- Setup & Fixtures
    let docs = read_docs()?;
    let documented: Vec<String> = table_rows(&docs)?
        .into_iter()
        .map(|row| row.capability)
        .collect();
    let declared = kernel_wire_names();

    // -- Exec & Check
    assert_eq!(
        documented, declared,
        "the table must list every capability once, in declaration order"
    );
    Ok(())
}

/// WHEN the Capability names table is read, THE table SHALL name the command each
/// capability makes the host call: the capability's own wire name, but for `tool`.
#[test]
fn test_plugin_docs_capability_table_names_each_command() -> Result<()> {
    // -- Setup & Fixtures
    let docs = read_docs()?;
    let rows = table_rows(&docs)?;
    assert!(!rows.is_empty(), "the docs must carry the capability table");

    // -- Exec & Check
    for row in rows {
        let expected = match row.capability.as_str() {
            "tool" => TOOL_COMMAND.to_string(),
            capability => format!("`{capability}`"),
        };
        assert_eq!(
            row.command, expected,
            "the {} row must name its command",
            row.capability
        );
    }
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The page text, read from the workspace root this crate sits two levels below.
fn read_docs() -> Result<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join(DOCS_PAGE);
    Ok(std::fs::read_to_string(path)?)
}

/// Every data row of the Capability names table, in page order.
fn table_rows(docs: &str) -> Result<Vec<Row>> {
    let section = docs
        .split(TABLE_HEADING)
        .nth(1)
        .and_then(|rest| rest.split("\n#").next())
        .ok_or("the docs must carry the Capability names section")?;
    Ok(section.lines().filter_map(parse_row).collect())
}

/// One markdown table row, or `None` for the header and the separator line.
fn parse_row(line: &str) -> Option<Row> {
    let mut cells = line.split('|').map(str::trim);
    cells.next()?;
    let capability = cells.next()?.strip_prefix('`')?.strip_suffix('`')?;
    let command = cells.next()?;
    Some(Row {
        capability: capability.to_string(),
        command: command.to_string(),
    })
}

/// Every wire name in `PluginCapability::as_str`, in declaration order.
fn kernel_wire_names() -> Vec<String> {
    let body = KERNEL_SOURCE
        .split("pub const fn as_str(self) -> &'static str {")
        .nth(1)
        .unwrap_or_default();
    body.lines()
        .take_while(|line| !line.starts_with("    }"))
        .filter_map(|line| line.split('"').nth(1))
        .map(str::to_string)
        .collect()
}

// endregion: --- Test Support
