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

/// WHEN the user types behind the `/`, THE inline filter SHALL keep every host
/// row whose label holds the typed characters in order: the empty query keeps the
/// whole canonical order, and a query whose characters are not contiguous still
/// finds the commands it spells.
#[test]
fn test_protocol_slash_inline_filter_matches_as_a_subsequence() -> Result<()> {
    // -- Setup & Fixtures: the live canonical order.
    let canonical: Vec<SlashCommand> = SLASH_COMMAND_ORDER.to_vec();

    // -- Exec & Check: the empty query lists every host row, in declaration order.
    assert_eq!(host_suggestions("/"), canonical);

    // -- Exec & Check: a non-contiguous query finds the commands its characters
    // spell out, in declaration order.
    assert_eq!(
        host_suggestions("/cp"),
        vec![
            SlashCommand::Compact,
            SlashCommand::Uncompact,
            SlashCommand::Mcp,
        ],
        "/cp skips the letters between the c and the p"
    );
    assert_eq!(
        host_suggestions("/cmp"),
        vec![SlashCommand::Compact, SlashCommand::Uncompact],
        "/cmp skips the o and the p"
    );
    assert_eq!(
        host_suggestions("/st"),
        vec![SlashCommand::Stats, SlashCommand::Status]
    );
    assert_eq!(host_suggestions("/ses"), vec![SlashCommand::Session]);

    // -- Exec & Check: the query reads the same in every case.
    assert_eq!(host_suggestions("/CP"), host_suggestions("/cp"));

    // -- Exec & Check: a query whose characters appear in another order, a query
    // with no match, and a line with no leading `/` list nothing.
    assert!(
        host_suggestions("/tc").is_empty(),
        "/tc names no label in that order"
    );
    assert!(host_suggestions("/x").is_empty());
    assert!(host_suggestions("hello").is_empty());
    Ok(())
}

/// WHEN the session holds plugin commands, THE inline filter SHALL answer the
/// host rows first and the plugin rows after them, keeping the one subsequence
/// rule for both; a plugin row's label is its name behind a `/`, and its
/// description matches nothing.
#[test]
fn test_protocol_slash_inline_filter_appends_plugin_rows() -> Result<()> {
    // -- Setup & Fixtures
    let plugins = vec![
        summary("team", TEAM_DESCRIPTION),
        summary("deploy", DEPLOY_DESCRIPTION),
    ];

    // -- Exec & Check: no query keeps every host row, then every plugin row.
    let rows = filter_inline_slash_suggestions("/", &plugins);
    assert_eq!(rows.len(), SLASH_COMMAND_ORDER.len() + plugins.len());
    assert_eq!(
        rows.get(SLASH_COMMAND_ORDER.len()),
        Some(&InlineSlashSuggestion::Plugin(summary(
            "team",
            TEAM_DESCRIPTION
        ))),
        "the plugin rows follow the host rows, in declaration order"
    );
    assert_eq!(
        rows.last(),
        Some(&InlineSlashSuggestion::Plugin(summary(
            "deploy",
            DEPLOY_DESCRIPTION
        )))
    );

    // -- Exec & Check: one query answers the host rows it matches, then the
    // plugin rows it matches.
    assert_eq!(
        filter_inline_slash_suggestions("/t", &plugins),
        vec![
            InlineSlashSuggestion::Host(SlashCommand::Compact),
            InlineSlashSuggestion::Host(SlashCommand::Uncompact),
            InlineSlashSuggestion::Host(SlashCommand::Stats),
            InlineSlashSuggestion::Host(SlashCommand::Status),
            InlineSlashSuggestion::Host(SlashCommand::Agent),
            InlineSlashSuggestion::Host(SlashCommand::Theme),
            InlineSlashSuggestion::Host(SlashCommand::Tools),
            InlineSlashSuggestion::Plugin(summary("team", TEAM_DESCRIPTION)),
        ],
        "every label holding a t is offered, host rows first"
    );
    assert_eq!(
        filter_inline_slash_suggestions("/te", &plugins),
        vec![
            InlineSlashSuggestion::Host(SlashCommand::Theme),
            InlineSlashSuggestion::Plugin(summary("team", TEAM_DESCRIPTION)),
        ]
    );

    // -- Exec & Check: a plugin row's label is its name behind a `/`.
    assert_eq!(
        InlineSlashSuggestion::Plugin(summary("team", TEAM_DESCRIPTION)).label(),
        "/team"
    );
    assert_eq!(
        InlineSlashSuggestion::Host(SlashCommand::Theme).label(),
        "/theme"
    );

    // -- Exec & Check: a description is content the row displays, so a query only
    // a description spells matches no row.
    assert_eq!(TEAM_DESCRIPTION, "Coordinate the team on the request.");
    assert!(
        filter_inline_slash_suggestions("/coord", &plugins).is_empty(),
        "a description's letters must not match a row"
    );

    // -- Exec & Check: text past the command token matches no row, so the list
    // closes, and a pool of no commands leaves the host rows alone.
    assert!(filter_inline_slash_suggestions("/team foo", &plugins).is_empty());
    assert_eq!(
        filter_inline_slash_suggestions("/t", &[]),
        vec![
            InlineSlashSuggestion::Host(SlashCommand::Compact),
            InlineSlashSuggestion::Host(SlashCommand::Uncompact),
            InlineSlashSuggestion::Host(SlashCommand::Stats),
            InlineSlashSuggestion::Host(SlashCommand::Status),
            InlineSlashSuggestion::Host(SlashCommand::Agent),
            InlineSlashSuggestion::Host(SlashCommand::Theme),
            InlineSlashSuggestion::Host(SlashCommand::Tools),
        ]
    );
    Ok(())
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
            SlashCommand::Tools,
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
    assert_eq!(SlashCommand::Tools.label(), "/tools");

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

/// WHEN a submission names a registered command, THE resolve_plugin_command
/// function SHALL answer that command, with the text after its token as args.
#[test]
fn test_protocol_slash_resolve_plugin_command_matches_its_token() -> Result<()> {
    // -- Setup & Fixtures
    let registry = command_registry(&["team"]);

    // -- Exec & Check
    let bare = resolve_plugin_command("/team", &registry).ok_or("a bare command resolves")?;
    assert_eq!(bare.command.name, "team");
    assert_eq!(bare.args, "");

    let with_args = resolve_plugin_command("  /team refactor the parser  ", &registry)
        .ok_or("a command with arguments resolves")?;
    assert_eq!(with_args.command.name, "team");
    assert_eq!(with_args.args, "refactor the parser");

    let inner_space = resolve_plugin_command("/team   refactor   it", &registry)
        .ok_or("a command with spaced arguments resolves")?;
    assert_eq!(inner_space.args, "refactor   it");
    Ok(())
}

/// WHEN a plugin command is confirmed, THE resolve_plugin_prompt function SHALL
/// answer the prompt that command runs: its instruction alone when nothing
/// followed, and its instruction then the arguments on their own lines otherwise.
#[test]
fn test_protocol_slash_resolve_plugin_prompt_composes_the_turn() -> Result<()> {
    // -- Setup & Fixtures
    let registry = command_registry(&["team"]);
    let instruction = registry
        .get("team")
        .map(|command| command.instruction.clone())
        .ok_or("the registry holds the command")?;

    // -- Exec & Check
    assert_eq!(
        resolve_plugin_prompt("/team", &registry).as_deref(),
        Some(instruction.as_str()),
        "a bare invocation runs the instruction alone"
    );
    assert_eq!(
        resolve_plugin_prompt("/team refactor the parser", &registry)
            .as_deref()
            .map(str::to_string),
        Some(format!("{instruction}\n\nrefactor the parser")),
        "the arguments follow the instruction, never replace it"
    );
    assert!(
        resolve_plugin_prompt("/nope", &registry).is_none(),
        "an unregistered line composes no prompt"
    );
    Ok(())
}

/// WHEN a submission reaches past the command token, THE resolve_plugin_command
/// function SHALL answer nothing. A longer word is not the command, and an input
/// with no `/` names no command at all.
#[test]
fn test_protocol_slash_resolve_plugin_command_respects_the_token_boundary() -> Result<()> {
    // -- Setup & Fixtures
    let registry = command_registry(&["team"]);

    // -- Exec & Check
    assert!(
        resolve_plugin_command("/teamword", &registry).is_none(),
        "/teamword is not /team"
    );
    assert!(
        resolve_plugin_command("team", &registry).is_none(),
        "a submission without a leading / names no command"
    );
    assert!(
        resolve_plugin_command("/", &registry).is_none(),
        "an empty command names no command"
    );
    assert!(
        resolve_plugin_command("/nope", &registry).is_none(),
        "an unregistered command resolves nothing"
    );
    assert!(
        resolve_plugin_command("/team", &BTreeMap::new()).is_none(),
        "an empty registry resolves nothing"
    );
    Ok(())
}

/// WHEN a registry holds `Help`, THE resolve_plugin_command function SHALL
/// answer that exact key only: `/help` names the host's command, not the plugin's.
/// Case normalization belongs to the surface, never to this lookup.
#[test]
fn test_protocol_slash_resolve_plugin_command_is_case_sensitive() -> Result<()> {
    // -- Setup & Fixtures
    let registry = command_registry(&["Help"]);

    // -- Exec & Check
    assert!(
        resolve_plugin_command("/Help", &registry).is_some(),
        "an exact match resolves"
    );
    assert!(
        resolve_plugin_command("/help", &registry).is_none(),
        "a differing case names no registered command"
    );
    Ok(())
}

// -- Test Support

/// The host rows the filter answered for `input` with no plugin commands in the
/// session.
fn host_suggestions(input: &str) -> Vec<SlashCommand> {
    filter_inline_slash_suggestions(input, &[])
        .into_iter()
        .filter_map(|suggestion| match suggestion {
            InlineSlashSuggestion::Host(command) => Some(command),
            InlineSlashSuggestion::Plugin(_) => None,
        })
        .collect()
}

/// The description the fixtures' `team` command carries.
const TEAM_DESCRIPTION: &str = "Coordinate the team on the request.";

/// The description the fixtures' `deploy` command carries.
const DEPLOY_DESCRIPTION: &str = "Ship the build to staging.";

/// The summary a loaded plugin's command publishes for the fixtures.
fn summary(name: &str, description: &str) -> PluginCommandSummary {
    PluginCommandSummary {
        name: name.to_string(),
        description: description.to_string(),
    }
}

/// A registry holding one command per name, each carrying the same instruction.
fn command_registry(names: &[&str]) -> BTreeMap<String, PluginCommand> {
    names
        .iter()
        .map(|name| {
            (
                name.to_string(),
                PluginCommand {
                    name: name.to_string(),
                    description: "Coordinate the team".to_string(),
                    instruction: "Coordinate the team on the request.".to_string(),
                    tools: Vec::new(),
                },
            )
        })
        .collect()
}

/// Each slash row names the outcome the user wants, never the mechanism that
/// carries it: no "Open … panel" copy, and the fourteen rows in canonical order.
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
        "Show the active persona's tools and permissions",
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
