use nu_plugin::EvaluatedCall;
use nu_protocol::{LabeledError, Value};

use super::closure_support::nu_value_to_json;
use agnt_runtime::tools::authz::{PermissionsConfig, PermissionsOverlay, ToolVisibility};

pub(super) fn resolve_effective_permissions_config(
    call: &EvaluatedCall,
    plugin_config: &agnt_runtime::config::PluginConfig,
    agent_overlay: Option<&PermissionsOverlay>,
    interactive: bool,
) -> Result<
    (
        PermissionsConfig,          // base — raw plugin config, no overlays
        PermissionsConfig,          // effective — base + agent_overlay + CLI
        Option<PermissionsOverlay>, // cli_overlay — parsed --permissions flag
        String,                     // startup summary message
    ),
    LabeledError,
> {
    let cli_permissions: Option<Value> = call.get_flag("permissions").ok().flatten();

    // Parse CLI overlay separately so it can be re-applied during persona switches.
    // The flag arrives as a nu value; the overlay reads JSON, so the conversion
    // happens once here, at the plugin edge.
    let cli_overlay: Option<PermissionsOverlay> = cli_permissions
        .as_ref()
        .map(|value| {
            let invalid = |detail: String| {
                LabeledError::new("Invalid --permissions value").with_label(detail, value.span())
            };
            let json = nu_value_to_json(value).map_err(|e| invalid(e.to_string()))?;
            PermissionsOverlay::parse_from_cli_value(&json).map_err(invalid)
        })
        .transpose()?;

    // Build permission chain: base → agent_overlay → CLI
    // CLI always wins (highest precedence). The plugin runs in a pipeline, not
    // a Headless log: it keeps every rule but `deny` visible, exactly as before.
    let (base, effective, startup_message) = PermissionsConfig::resolve_effective(
        plugin_config,
        agent_overlay,
        cli_overlay.as_ref(),
        interactive,
        ToolVisibility::DenyExcluded,
    );

    Ok((base, effective, cli_overlay, startup_message))
}
