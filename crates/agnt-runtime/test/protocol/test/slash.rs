use super::*;

// === Tests: slash ===

#[test]
fn parse_slash_command_exact_matches() {
    let cases: &[(&str, SlashCommand)] = &[
        ("   /compact   ", SlashCommand::Compact),
        (" /uncompact ", SlashCommand::Uncompact),
        (" /mcp ", SlashCommand::Mcp),
        (" /help ", SlashCommand::Help),
        (" /stats ", SlashCommand::Stats),
        (" /status ", SlashCommand::Status),
        (" /models ", SlashCommand::Models),
        ("/agent", SlashCommand::Agent),
        ("/session", SlashCommand::Session),
        ("/SESSION", SlashCommand::Session),
        ("/session abc123", SlashCommand::Session),
        ("/plugins", SlashCommand::Plugins),
    ];

    for (input, expected) in cases {
        assert_eq!(
            parse_slash_command(input),
            SlashParseResult::Command(*expected),
            "input={input}"
        );
    }
}

#[test]
fn parse_slash_command_negative_cases() {
    assert_eq!(
        parse_slash_command("hello world"),
        SlashParseResult::NotSlash
    );
    assert_eq!(
        parse_slash_command("/compact now"),
        SlashParseResult::Unknown("/compact now".to_string())
    );
    assert_eq!(
        parse_slash_command("/agents"),
        SlashParseResult::Unknown("/agents".to_string())
    );
    assert_eq!(
        parse_slash_command("/stats off"),
        SlashParseResult::Unknown("/stats off".to_string())
    );
}

#[test]
fn inline_slash_filter_is_prefix_based_and_deterministic() {
    assert_eq!(
        filter_inline_slash_suggestions("/"),
        vec![
            SlashCommand::Compact,
            SlashCommand::Uncompact,
            SlashCommand::Mcp,
            SlashCommand::Help,
            SlashCommand::Stats,
            SlashCommand::Status,
            SlashCommand::Models,
            SlashCommand::Agent,
            SlashCommand::New,
            SlashCommand::Session,
            SlashCommand::Theme,
            SlashCommand::Skills,
            SlashCommand::Plugins,
        ]
    );
    assert_eq!(
        filter_inline_slash_suggestions("/c"),
        vec![SlashCommand::Compact]
    );
    assert_eq!(
        filter_inline_slash_suggestions("/co"),
        vec![SlashCommand::Compact]
    );
    assert_eq!(
        filter_inline_slash_suggestions("/m"),
        vec![SlashCommand::Mcp, SlashCommand::Models]
    );
    assert_eq!(
        filter_inline_slash_suggestions("/st"),
        vec![SlashCommand::Stats, SlashCommand::Status]
    );
    assert_eq!(
        filter_inline_slash_suggestions("/p"),
        vec![SlashCommand::Plugins]
    );
    assert!(filter_inline_slash_suggestions("/x").is_empty());
    assert!(filter_inline_slash_suggestions("hello").is_empty());
}

#[test]
fn slash_command_catalog_exports_expected_labels_and_order() {
    assert_eq!(
        SLASH_COMMAND_ORDER,
        [
            SlashCommand::Compact,
            SlashCommand::Uncompact,
            SlashCommand::Mcp,
            SlashCommand::Help,
            SlashCommand::Stats,
            SlashCommand::Status,
            SlashCommand::Models,
            SlashCommand::Agent,
            SlashCommand::New,
            SlashCommand::Session,
            SlashCommand::Theme,
            SlashCommand::Skills,
            SlashCommand::Plugins,
        ]
    );

    assert_eq!(SlashCommand::Compact.label(), "/compact");
    assert_eq!(SlashCommand::Uncompact.label(), "/uncompact");
    assert_eq!(SlashCommand::Mcp.label(), "/mcp");
    assert_eq!(SlashCommand::Help.label(), "/help");
    assert_eq!(SlashCommand::Stats.label(), "/stats");
    assert_eq!(SlashCommand::Status.label(), "/status");
    assert_eq!(SlashCommand::Models.label(), "/models");
    assert_eq!(SlashCommand::Agent.label(), "/agent");
    assert_eq!(SlashCommand::New.label(), "/new");
    assert_eq!(SlashCommand::Session.label(), "/session");
    assert_eq!(SlashCommand::Theme.label(), "/theme");
    assert_eq!(SlashCommand::Skills.label(), "/skills");
    assert_eq!(SlashCommand::Plugins.label(), "/plugins");

    assert!(!SlashCommand::Compact.summary().is_empty());
    assert!(!SlashCommand::Uncompact.summary().is_empty());
    assert!(!SlashCommand::Mcp.summary().is_empty());
    assert!(!SlashCommand::Help.summary().is_empty());
    assert_eq!(SlashCommand::Stats.label(), "/stats");
    assert_eq!(
        SlashCommand::Stats.summary(),
        "Toggle the render-stats popup"
    );
    assert!(!SlashCommand::Status.summary().is_empty());
    assert!(!SlashCommand::Models.summary().is_empty());
    assert!(!SlashCommand::Agent.summary().is_empty());
    assert!(!SlashCommand::New.summary().is_empty());
    assert!(!SlashCommand::Session.summary().is_empty());
    assert!(!SlashCommand::Theme.summary().is_empty());
    assert!(!SlashCommand::Skills.summary().is_empty());
    assert_eq!(
        SlashCommand::Plugins.summary(),
        "List loaded and skipped plugins"
    );

    assert_eq!(SlashCommand::Agent.label(), "/agent");
    assert_eq!(SlashCommand::Agent.summary(), "Switch agent persona");
}

#[test]
fn extract_session_id_variants() {
    assert_eq!(extract_session_id("/session"), None);
    assert_eq!(extract_session_id("/session abc123"), Some("abc123"));
    assert_eq!(extract_session_id("/SESSION abc123"), Some("abc123"));
    assert_eq!(extract_session_id("/Session abc123"), Some("abc123"));
    assert_eq!(extract_session_id("  /session   abc123  "), Some("abc123"));
}

/// Each slash row names the outcome the user wants, never the mechanism that
/// carries it: no "Open … panel" copy, and the thirteen rows in canonical order.
#[test]
fn test_slash_command_summaries_name_outcomes() -> Result<()> {
    // -- Setup & Fixtures
    let expected = [
        "Force compaction now",
        "Undo the newest compaction",
        "Enable or disable MCP servers",
        "View key help",
        "Toggle the render-stats popup",
        "View runtime status",
        "Switch the active model",
        "Switch agent persona",
        "Start a new session",
        "Switch to an existing session",
        "Switch color theme",
        "List available skills",
        "List loaded and skipped plugins",
    ];

    // -- Exec
    let found: Vec<&str> = SLASH_COMMAND_ORDER
        .iter()
        .map(SlashCommand::summary)
        .collect();

    // -- Check
    assert_eq!(
        found.as_slice(),
        expected.as_slice(),
        "every row must name its outcome"
    );
    Ok(())
}
