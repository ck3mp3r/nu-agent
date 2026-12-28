//! The `/tools` message and launcher entry: the posting converts to the loop's message
//! with its kernel rows intact, and the launcher carries the Tools action last.

use agnt_kernel::{ToolPermissionAction, ToolPermissionRow};
use agnt_runtime::protocol::slash::SlashCommand;

use crate::tty_loop::picker::PickerPools;

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// One tool row as the snapshot delivered it.
fn row(name: &str, action: ToolPermissionAction, visible: bool) -> ToolPermissionRow {
    ToolPermissionRow {
        name: name.to_string(),
        action,
        visible,
    }
}

// endregion: --- Fixtures

/// WHEN the Tools posting converts, THEN the loop's message SHALL carry every row's
/// name, action, and visibility unchanged: the words are the drawer's, never the
/// message's.
#[test]
fn test_tty_loop_msg_tools_block_conversion() -> Result<()> {
    // -- Setup & Fixtures
    let rows = vec![
        row("read", ToolPermissionAction::Allow, true),
        row("bash", ToolPermissionAction::Ask, true),
        row("write", ToolPermissionAction::Deny, false),
    ];

    // -- Exec
    let msg = LoopPosting::ToolsBlock(rows.clone()).into_msg();

    // -- Check
    assert_eq!(
        msg,
        LoopMsg::ToolsBlock(rows),
        "the conversion delivers the kernel rows verbatim"
    );
    Ok(())
}

/// WHEN the launcher pool is built, THEN its tenth row is the Tools action, serving the
/// `/tools` command line the launcher hands over.
#[test]
fn test_tty_loop_msg_launcher_commands_tools_appended() -> Result<()> {
    // -- Setup & Fixtures
    let selector = PickerPools::default().launcher();

    // -- Exec
    let rows = selector.filtered();
    let last = rows.last().ok_or("the launcher should carry a row")?;

    // -- Check
    assert_eq!(rows.len(), 10, "one row per launcher action: {rows:?}");
    assert_eq!(last.label, "Tools", "the last action is the Tools row");
    assert_eq!(
        last.summary,
        "Show the active persona's tools and permissions"
    );
    assert_eq!(
        last.submission(),
        SlashCommand::Tools.label(),
        "the row hands over the Tools command line"
    );
    Ok(())
}

/// WHEN the launcher pool is built, THEN the nine actions ahead of Tools keep their
/// standing order, so an action's press still serves the command it always did.
#[test]
fn test_tty_loop_msg_launcher_commands_order_stable() -> Result<()> {
    // -- Setup & Fixtures
    let standing = [
        SlashCommand::Help,
        SlashCommand::Status,
        SlashCommand::Mcp,
        SlashCommand::Skills,
        SlashCommand::Plugins,
        SlashCommand::Models,
        SlashCommand::Agent,
        SlashCommand::Session,
        SlashCommand::Theme,
        SlashCommand::Tools,
    ];

    // -- Exec
    let selector = PickerPools::default().launcher();
    let commands: Vec<String> = selector
        .filtered()
        .iter()
        .map(|row| row.submission().to_string())
        .collect();

    // -- Check
    let expected: Vec<String> = standing
        .iter()
        .map(|command| command.label().to_string())
        .collect();
    assert_eq!(
        commands, expected,
        "the launcher commands keep their standing order"
    );
    Ok(())
}
