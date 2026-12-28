//! The `/tools` slash row: its words, its parse, and its place in the catalog.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN SlashCommand::Tools renders its row words, THE label SHALL be "/tools"
/// and the summary SHALL name the panel the row opens.
#[test]
fn test_protocol_slash_tools_label_and_summary() -> Result<()> {
    // -- Setup & Fixtures
    let command = SlashCommand::Tools;

    // -- Exec
    let label = command.label();
    let summary = command.summary();

    // -- Check
    assert_eq!(label, "/tools");
    assert_eq!(summary, "Show the active persona's tools and permissions");
    Ok(())
}

/// WHEN the parse map receives `/tools` in any case, THE parse_slash_command
/// function SHALL resolve each to SlashCommand::Tools, as it resolves `/mcp`.
#[test]
fn test_protocol_slash_parse_slash_command_tools() -> Result<()> {
    // -- Setup & Fixtures: the `/mcp` line, whose resolution rule `/tools` follows.
    let mcp = parse_slash_command("/mcp");
    let cases = ["/tools", "/TOOLS", "/Tools", "   /tools   "];

    // -- Exec & Check
    assert_eq!(mcp, SlashParseResult::Command(SlashCommand::Mcp));
    for input in cases {
        assert_eq!(
            parse_slash_command(input),
            SlashParseResult::Command(SlashCommand::Tools),
            "input={input}"
        );
    }

    // -- Exec & Check: a longer word behind the same prefix names no command.
    assert_eq!(
        parse_slash_command("/toolshed"),
        SlashParseResult::Unknown("/toolshed".to_string())
    );
    Ok(())
}

/// WHEN the standing order array is read, THE SLASH_COMMAND_ORDER array SHALL
/// hold SlashCommand::Tools exactly once, after its existing entries.
#[test]
fn test_protocol_slash_order_tools() -> Result<()> {
    // -- Setup & Fixtures
    let order: Vec<SlashCommand> = SLASH_COMMAND_ORDER.to_vec();

    // -- Exec
    let count = order
        .iter()
        .filter(|command| **command == SlashCommand::Tools)
        .count();
    let last = order.last().copied();

    // -- Check
    assert_eq!(count, 1, "the array names /tools once: {order:?}");
    assert_eq!(
        last,
        Some(SlashCommand::Tools),
        "every pre-existing entry keeps its place ahead of /tools"
    );
    Ok(())
}
