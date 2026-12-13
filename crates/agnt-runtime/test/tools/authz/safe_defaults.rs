use super::*;

use crate::config::PluginConfig;

#[test]
fn safe_defaults_mode_table() {
    // -- Setup & Fixtures
    let cases: Vec<(&str, bool, &str, PermissionAction)> = vec![
        (
            "tui mode global ask",
            true,
            "unknown_tool",
            PermissionAction::Ask,
        ),
        (
            "tty mode global deny",
            false,
            "unknown_tool",
            PermissionAction::Deny,
        ),
    ];

    // -- Exec & Check
    for (name, interactive, tool, expected) in cases {
        let config = PermissionsConfig::safe_defaults(interactive);
        assert_eq!(
            config.evaluate(tool, &args_map!({})).action,
            expected,
            "case '{name}'"
        );
    }

    let tty = PermissionsConfig::safe_defaults(false);
    for tool in ["read", "glob", "grep"] {
        assert!(
            tty.is_tool_visible(tool),
            "tty mode must keep '{tool}' visible"
        );
    }
    for tool in ["shell", "nu__shell", "edit"] {
        assert!(!tty.is_tool_visible(tool), "tty mode must hide '{tool}'");
    }
}

/// WHEN the shipped defaults are read for a Headless run, THEN the `ask`
/// default — `nu` — is hidden from the model's surface and every `allow`
/// default stays: the shipped headless surface is the reading half of what it
/// is interactively.
#[test]
fn safe_defaults_headless_offer_only_the_allow_defaults()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    // No `[permissions]` block: the shipped defaults apply.
    let plugin_config = PluginConfig::default();

    // -- Exec
    let headless =
        PermissionsConfig::from_plugin_config(&plugin_config, true, ToolVisibility::AllowOnly);

    // -- Check
    for tool in ["read", "glob", "grep", "ast", "c5t_get_task"] {
        assert!(
            headless.is_tool_visible(tool),
            "the shipped defaults offer '{tool}' to a headless run"
        );
    }
    assert!(
        !headless.is_tool_visible("nu"),
        "the shipped `ask` default must not reach a surface with no one to ask"
    );
    Ok(())
}

#[test]
fn ast_tool_defaults_to_allow() {
    // -- Setup & Fixtures
    let config = PermissionsConfig::safe_defaults(true);

    // -- Exec & Check
    assert_eq!(
        config.evaluate("ast", &args_map!({})).action,
        PermissionAction::Allow,
        "'ast' must default to allow"
    );
}
