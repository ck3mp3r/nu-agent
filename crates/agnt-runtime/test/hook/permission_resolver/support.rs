//! Shared fixtures for the permission resolver test modules.
//!
//! Holds the imports and the resolver/config builders every topical
//! permission-resolver test file needs. Sub-files pull them in with
//! `use super::*;`.

pub(super) use std::collections::HashMap;
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use std::path::Path;
pub(super) use std::path::PathBuf;
pub(super) use std::sync::{Arc, Mutex as StdMutex};

#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use crate::agent_context::AgentContext;
pub(super) use crate::bus::Bus;
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use crate::config::PluginConfig;
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use crate::config::PluginsConfig;
pub(super) use crate::hook::permission_resolver::{
    AsyncPermissionResolver, InteractivePermissionResolver, PolicyPermissionResolver,
};
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use crate::plugin::PluginHost;
pub(super) use crate::protocol::event::PermissionDecision as ProtocolPermissionDecision;
pub(super) use crate::tools::authz::{
    PermissionAction, PermissionDecision as AuthzPermissionDecision, PermissionRuleMatch,
    PermissionsConfig, SessionGrantCache,
};
pub(super) use crate::tools::closure::ClosureRegistry;
pub(super) use crate::tools::handler::McpToolRegistry;
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use crate::tools::mcp::client::McpToolDefinition;
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) use crate::types::ToolServer;
pub(super) use agnt_kernel::PermissionRecord;

pub(super) type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Build a resolver pair for interactive tests: resolver + bus.
///
/// Uses the process cwd — fine for tests that pass absolute paths.
pub(super) fn make_interactive(
    permissions: PermissionsConfig,
) -> (InteractivePermissionResolver, Bus) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    make_interactive_with_cwd(permissions, cwd)
}

/// Build a resolver pair for interactive tests with an explicit MCP registry: the
/// arms a tool's name classifies to, so a call whose source the gate must name can
/// be gated.
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) fn make_interactive_with_mcp_registry(
    permissions: PermissionsConfig,
    registry: Arc<McpToolRegistry>,
) -> (InteractivePermissionResolver, Bus) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let bus = Bus::default();
    let pending = Arc::new(StdMutex::new(HashMap::new()));
    let resolver = InteractivePermissionResolver::new(
        Arc::clone(&pending),
        Arc::new(permissions),
        Arc::new(StdMutex::new(SessionGrantCache::default())),
        Arc::new(ClosureRegistry::default()),
        registry,
        cwd,
    );
    (resolver, bus)
}

/// Build a resolver pair for interactive tests with an explicit cwd.
pub(super) fn make_interactive_with_cwd(
    permissions: PermissionsConfig,
    cwd: std::path::PathBuf,
) -> (InteractivePermissionResolver, Bus) {
    let bus = Bus::default();
    let pending = Arc::new(StdMutex::new(HashMap::new()));
    let resolver = InteractivePermissionResolver::new(
        Arc::clone(&pending),
        Arc::new(permissions),
        Arc::new(StdMutex::new(SessionGrantCache::default())),
        Arc::new(ClosureRegistry::default()),
        Arc::new(McpToolRegistry::empty()),
        cwd,
    );
    (resolver, bus)
}

pub(super) fn make_policy(permissions: PermissionsConfig) -> PolicyPermissionResolver {
    PolicyPermissionResolver {
        permissions: Arc::new(permissions),
        session_grants: Arc::new(StdMutex::new(SessionGrantCache::default())),
        closure_registry: Arc::new(ClosureRegistry::default()),
        mcp_registry: Arc::new(McpToolRegistry::empty()),
        turn_tools: None,
    }
}

/// `safe_defaults(false)` → global Deny.
/// All tools that don't match an explicit allow rule will be Deny.
pub(super) fn deny_all_config() -> PermissionsConfig {
    PermissionsConfig::safe_defaults(false)
}

/// `safe_defaults(true)` → global Ask, but "read" is explicitly Allow.
/// Use "read" as the "explicit allow" tool in tests.
pub(super) fn ask_global_with_read_allowed_config() -> PermissionsConfig {
    PermissionsConfig::safe_defaults(true)
}

/// A tool name that is not in the explicit allow list of safe_defaults(true)
/// so it falls through to the global Ask action.
pub(super) const ASK_TOOL: &str = "some_mcp_tool";

/// A tool that is explicitly allowed in `safe_defaults(true)`.
pub(super) const ALLOW_TOOL: &str = "read";

/// Global Deny with no tool rules — every tool is denied without a prompt.
pub(super) fn deny_all_toml_config() -> PermissionsConfig {
    let mut deny_all = toml::value::Table::new();
    deny_all.insert("*".to_string(), toml::Value::String("deny".to_string()));
    PermissionsConfig::from_toml(&toml::Value::Table(deny_all), true)
}

/// Every gate record already queued on the dispositions subscriber.
pub(super) fn drain(
    rx: &mut agnt_kernel::bus::StrictSubscription<PermissionRecord>,
) -> Vec<PermissionRecord> {
    let mut records = Vec::new();
    while let Ok(record) = rx.try_recv() {
        records.push(record);
    }
    records
}

/// The request id of the first `Requested` record in `records`.
pub(super) fn request_id_of(records: &[PermissionRecord]) -> Result<agnt_kernel::RequestId> {
    records
        .iter()
        .find_map(|record| match record {
            PermissionRecord::Requested { request_id, .. } => Some(request_id.clone()),
            _ => None,
        })
        .ok_or_else(|| "should have published a Requested record".into())
}

// region:    --- Test Support

/// Deliver `decision` for `request_id`, unblocking the waiting `resolve()`.
///
/// Performs the same mutation the production seam performs: the orchestrator's
/// `PermissionStage` and the ACP permission bridge remove the request's oneshot
/// sender from the shared pending map and send the decision on it.
pub(crate) fn submit_decision(
    resolver: &InteractivePermissionResolver,
    request_id: &str,
    decision: ProtocolPermissionDecision,
) {
    if let Some(tx) = resolver
        .pending
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(request_id)
    {
        let _ = tx.send(decision);
    }
}

// endregion: --- Test Support

// region:    --- Plugin host fixtures

/// A host over `workdir` that has loaded every plugin `plugins` holds, publishing
/// its facts and watching its cancel on `bus`.
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) async fn loaded_host_on(
    bus: Bus,
    workdir: &Path,
    plugins: &Path,
    config: PluginConfig,
) -> Result<PluginHost> {
    let mut host = PluginHost::new(workdir.to_path_buf(), ToolServer::new().run(), bus, config);
    host.load(plugins, AgentContext::default()).await;
    Ok(host)
}

/// A host on its own bus over `workdir` that has loaded every plugin `plugins`
/// holds.
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) async fn loaded_host(workdir: &Path, plugins: &Path) -> Result<PluginHost> {
    loaded_host_on(Bus::default(), workdir, plugins, PluginConfig::default()).await
}

/// A plugin directory under `workdir` holding one plugin whose script is
/// `script`, and the directory the host scans.
#[cfg(all(test, feature = "plugin-nu"))]
pub(super) fn written_plugin(workdir: &Path, script: &str) -> Result<PathBuf> {
    let plugins = workdir.join("plugins");
    let plugin = plugins.join("boom");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(plugin.join("mod.nu"), script)?;
    Ok(plugins)
}

// endregion: --- Plugin host fixtures
