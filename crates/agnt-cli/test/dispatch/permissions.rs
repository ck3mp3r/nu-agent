use super::*;

use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::tools::authz::PermissionAction;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn test_dispatch_permissions_no_overlay_reports_inactive() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let (base, effective, cli_overlay, summary) =
        resolve_effective_permissions_from_clap(&plugin_config, None, AgentMode::Tui);

    // -- Check
    assert!(cli_overlay.is_none());
    assert!(
        summary.contains("overlay_active=false"),
        "summary={summary}"
    );
    assert_eq!(base.summary().global, effective.summary().global);
    Ok(())
}

#[test]
fn test_dispatch_permissions_agent_overlay_reports_active() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();
    let overlay = PermissionsOverlay::default();

    // -- Exec
    let (_base, _effective, cli_overlay, summary) =
        resolve_effective_permissions_from_clap(&plugin_config, Some(&overlay), AgentMode::Tty);

    // -- Check
    assert!(cli_overlay.is_none());
    assert!(summary.contains("overlay_active=true"), "summary={summary}");
    Ok(())
}

#[test]
fn test_dispatch_permissions_interactive_selects_global_action() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let (interactive_base, _eff, _cli, _summary) =
        resolve_effective_permissions_from_clap(&plugin_config, None, AgentMode::Tui);
    let (non_interactive_base, _eff, _cli, _summary) =
        resolve_effective_permissions_from_clap(&plugin_config, None, AgentMode::Headless);

    // -- Check
    assert_eq!(interactive_base.summary().global, PermissionAction::Ask);
    assert_eq!(
        non_interactive_base.summary().global,
        PermissionAction::Deny
    );
    Ok(())
}

/// WHEN the CLI resolves the permissions of a run, THEN the tool surface it
/// offers follows the mode: `nu` is the shipped `ask` default, so only the modes
/// that can ask may offer it.
#[test]
fn test_dispatch_permissions_mode_selects_the_tool_surface() -> Result<()> {
    // -- Setup & Fixtures
    let plugin_config = PluginConfig::default();

    // -- Exec
    let (tui, _eff, _cli, _summary) =
        resolve_effective_permissions_from_clap(&plugin_config, None, AgentMode::Tui);
    let (tty, _eff, _cli, _summary) =
        resolve_effective_permissions_from_clap(&plugin_config, None, AgentMode::Tty);
    let (headless, _eff, _cli, _summary) =
        resolve_effective_permissions_from_clap(&plugin_config, None, AgentMode::Headless);

    // -- Check: an `ask` tool is offered wherever a card can still be answered.
    assert!(
        tui.is_tool_visible("nu"),
        "the TUI asks, so `ask` tools stay offered"
    );
    assert!(
        tty.is_tool_visible("nu"),
        "the TTY asks inline, so `ask` tools stay offered"
    );
    assert!(
        !headless.is_tool_visible("nu"),
        "headless has no one to ask: an `ask` tool must not be offered"
    );

    // -- Check: an `allow` tool is offered on every surface.
    for (mode, config) in [
        (AgentMode::Tui, &tui),
        (AgentMode::Tty, &tty),
        (AgentMode::Headless, &headless),
    ] {
        assert!(
            config.is_tool_visible("read"),
            "`allow` tools stay offered in {mode:?}"
        );
    }
    Ok(())
}
