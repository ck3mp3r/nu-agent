//! clap-based permissions resolution for the CLI.

use agnt_runtime::config::PluginConfig;
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::tools::authz::{PermissionsConfig, PermissionsOverlay};

use super::mode_policy::ModePolicy;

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
    let (base, effective, startup_message) = PermissionsConfig::resolve_effective(
        plugin_config,
        agent_overlay,
        None,
        mode.is_tui(),
        mode.tool_visibility(),
    );
    (base, effective, None, startup_message)
}

// endregion: --- Functions

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/permissions.rs"]
mod permissions_test;

// endregion: --- Tests
