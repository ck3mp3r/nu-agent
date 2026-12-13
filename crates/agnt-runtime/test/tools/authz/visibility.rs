use super::*;

use crate::config::PluginConfig;

// ── is_tool_visible tests ──────────────────────────────────────────────

#[test]
fn is_tool_visible_table() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    type Case = (&'static str, &'static str, Vec<(&'static str, bool)>);

    let cases: Vec<Case> = vec![
        (
            "global ask",
            r#"
"*" = "ask"
"#,
            vec![("shell", true), ("read", true)],
        ),
        (
            "global allow",
            r#"
"*" = "allow"
"#,
            vec![("shell", true)],
        ),
        (
            "global deny",
            r#"
"*" = "deny"
"#,
            vec![("shell", false), ("read", false)],
        ),
        (
            "tool level deny",
            r#"
"*" = "ask"
shell = "deny"
"#,
            vec![("shell", false), ("read", true)],
        ),
        (
            "granular deny with tool level ask",
            r#"
"*" = "ask"
[shell.command]
"kubectl delete *" = "deny"
"*" = "ask"
"#,
            vec![("shell", true)],
        ),
        (
            "specificity over global",
            r#"
"*" = "deny"
read = "allow"
"#,
            vec![("read", true), ("shell", false), ("edit", false)],
        ),
    ];

    // -- Exec & Check
    for (name, toml_src, checks) in cases {
        let value: toml::Value = toml::from_str(toml_src)?;
        let config = PermissionsConfig::from_toml(&value, true);
        for (tool, expected) in checks {
            assert_eq!(
                config.is_tool_visible(tool),
                expected,
                "case '{name}': is_tool_visible({tool})"
            );
        }
    }

    Ok(())
}

/// A config parsed from `toml_src` for a run whose surface is `visibility`.
///
/// Goes through the construction path the run uses, so the filter a test reads
/// is the one production sets.
fn config_with(
    toml_src: &str,
    visibility: ToolVisibility,
) -> core::result::Result<PermissionsConfig, Box<dyn std::error::Error>> {
    let plugin_config = PluginConfig {
        permissions: Some(toml::from_str(toml_src)?),
        ..PluginConfig::default()
    };
    Ok(PermissionsConfig::from_plugin_config(
        &plugin_config,
        true,
        visibility,
    ))
}

/// WHEN the run's surface has no one to answer a card, THEN only an `allow`
/// rule reaches the model: every `ask` and `deny` tool is hidden.
#[test]
fn is_tool_visible_headless_table() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    type Case = (&'static str, &'static str, Vec<(&'static str, bool)>);

    let cases: Vec<Case> = vec![
        (
            "global ask",
            r#"
"*" = "ask"
"#,
            vec![("shell", false), ("read", false)],
        ),
        (
            "global allow",
            r#"
"*" = "allow"
"#,
            vec![("shell", true), ("read", true)],
        ),
        (
            "allow rule beside a tool level deny",
            r#"
"*" = "ask"
read = "allow"
shell = "deny"
"#,
            vec![("read", true), ("shell", false), ("edit", false)],
        ),
        (
            "tool level ask hides a globally allowed tool",
            r#"
"*" = "allow"
shell = "ask"
"#,
            vec![("read", true), ("shell", false)],
        ),
    ];

    // -- Exec & Check
    for (name, toml_src, checks) in cases {
        let config = config_with(toml_src, ToolVisibility::AllowOnly)?;
        for (tool, expected) in checks {
            assert_eq!(
                config.is_tool_visible(tool),
                expected,
                "case '{name}': is_tool_visible({tool})"
            );
        }
    }

    Ok(())
}

/// WHEN the run's surface can still ask, THEN an `ask` rule stays offered: the
/// filter hides `deny` alone.
#[test]
fn is_tool_visible_interactive_keeps_ask_offered()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let toml_src = r#"
"*" = "ask"
shell = "deny"
"#;

    // -- Exec
    let config = config_with(toml_src, ToolVisibility::DenyExcluded)?;

    // -- Check
    assert!(
        config.is_tool_visible("edit"),
        "an `ask` tool stays visible where it can be approved"
    );
    assert!(
        config.is_tool_visible("read"),
        "an `allow` tool stays visible"
    );
    assert!(
        !config.is_tool_visible("shell"),
        "a `deny` tool is hidden on every surface"
    );
    Ok(())
}
