//! clap-based permissions resolution for the CLI.

use agnt_runtime::config::PluginConfig;
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::tools::authz::{PermissionsConfig, PermissionsOverlay, ToolVisibility};

// region:    --- Functions

/// Build the base and effective permission configs for a run in `mode`.
///
/// The CLI has no `--permissions` flag, so the chain is `base → agent_overlay`.
/// Returns `(base, effective, cli_overlay, startup_summary)`; `cli_overlay` is
/// always `None` and is kept for parity with the plugin's runtime parameters.
pub fn resolve_effective_permissions_from_clap(
    plugin_config: &PluginConfig,
    agent_overlay: Option<&PermissionsOverlay>,
    mode: AgentMode,
) -> (
    PermissionsConfig,
    PermissionsConfig,
    Option<PermissionsOverlay>,
    String,
) {
    let (base, effective, startup_message) =
        agnt_runtime::tools::authz::resolve_effective_permissions(
            plugin_config,
            agent_overlay,
            None,
            mode.is_tui(),
            tool_visibility(mode),
        );
    (base, effective, None, startup_message)
}

// endregion: --- Functions

// region:    --- Support

/// The tool surface `mode` offers the model.
///
/// Headless has no one to answer a permission card, so a call it could not
/// authorise on the spot would only spend a turn to be denied: it offers
/// `allow` rules alone. The interactive modes keep every rule but `deny`, so an
/// `ask` tool stays visible and approvable.
fn tool_visibility(mode: AgentMode) -> ToolVisibility {
    match mode {
        AgentMode::Tui | AgentMode::Tty => ToolVisibility::DenyExcluded,
        AgentMode::Headless => ToolVisibility::AllowOnly,
    }
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/permissions.rs"]
mod permissions_test;

// endregion: --- Tests
