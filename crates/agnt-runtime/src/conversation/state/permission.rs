use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use agnt_kernel::{PermissionRecord, RequestId};

use crate::bus::{DispositionsTx, FactsTx, settle_permission};
use crate::conversation::runtime::PendingPermissions;
use crate::tools::authz::{PermissionsConfig, PermissionsOverlay, SessionGrantCache};

/// Tracks effective permissions state, the base config (without persona overlays),
/// and the CLI overlay so that agent persona switches preserve the correct precedence:
///
///   base → persona overlay → CLI overlay → effective
pub struct PermissionState {
    /// Raw plugin config without any persona overlays.
    base: PermissionsConfig,
    /// Current effective permissions (base + persona overlay + CLI overlay).
    permissions: PermissionsConfig,
    /// CLI `--permissions` overlay, re-applied after every persona switch so it
    /// always has highest precedence.
    cli_overlay: Option<PermissionsOverlay>,
    session_grants: Arc<Mutex<SessionGrantCache>>,
    startup_summary: String,
    startup_emitted: bool,
}

impl PermissionState {
    pub fn new(
        base: PermissionsConfig,
        permissions: PermissionsConfig,
        cli_overlay: Option<PermissionsOverlay>,
        session_grants: SessionGrantCache,
        startup_summary: String,
    ) -> Self {
        Self {
            base,
            permissions,
            cli_overlay,
            session_grants: Arc::new(Mutex::new(session_grants)),
            startup_summary,
            startup_emitted: false,
        }
    }

    pub fn permissions(&self) -> &PermissionsConfig {
        &self.permissions
    }

    /// Returns a clone of the `Arc` — both caller and `PermissionState` share
    /// the same underlying `SessionGrantCache`. Writes made through any clone
    /// (e.g., `insert_allow_always`) are immediately visible everywhere.
    pub fn session_grants_arc(&self) -> Arc<Mutex<SessionGrantCache>> {
        Arc::clone(&self.session_grants)
    }

    pub fn set_permissions(&mut self, permissions: PermissionsConfig, startup_summary: String) {
        self.permissions = permissions;
        self.startup_summary = startup_summary;
        // Set startup_emitted = false so the next execute_turn naturally emits
        // the new summary via emit_startup_summary_once.
        self.startup_emitted = false;
    }

    /// Apply a persona overlay during agent switch, preserving the correct
    /// precedence chain: base → persona overlay → CLI overlay → effective.
    ///
    /// Unlike `set_permissions`, this builds from `self.base` and re-applies
    /// `self.cli_overlay` so that the CLI `--permissions` flag always wins.
    pub fn with_agent_overlay(&mut self, overlay: &PermissionsOverlay) -> String {
        let mut config = self.base.clone();
        config = config.with_overlay(overlay);
        if let Some(cli) = &self.cli_overlay {
            config = config.with_overlay(cli);
        }
        let summary = config.summary();
        self.permissions = config;
        self.startup_summary = format!(
            "permissions policy (switch): overlay_active={} global={} tool_rules={}",
            !overlay.is_empty(),
            summary.global.as_str(),
            summary.tool_rule_count,
        );
        // Reset so the next execute_turn emits the summary immediately.
        self.startup_emitted = false;
        self.startup_summary.clone()
    }

    /// Clear all session grants. Used when switching agents so that
    /// "Allow always" grants from the previous agent do not persist.
    pub fn clear_session_grants(&self) {
        self.lock_session_grants().clear();
    }

    /// Clear session grants for tools belonging to a specific MCP server.
    /// Used when disabling an MCP server so that its tool grants are revoked.
    pub fn clear_session_grants_for_server(&self, server_name: &str) {
        self.lock_session_grants().clear_for_server(server_name);
    }

    /// The session grant cache, recovered if a grant write panicked mid-update.
    fn lock_session_grants(&self) -> MutexGuard<'_, SessionGrantCache> {
        self.session_grants
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn emit_startup_summary_once(&mut self) {
        if !self.startup_emitted {
            log::info!("{}", self.startup_summary);
            self.startup_emitted = true;
        }
    }
}

/// Settles the gates still open when the runtime is torn down.
///
/// The interactive resolver parks each prompted call on the shared pending map
/// and awaits the answer there. Every path that resolves a gate removes its
/// entry before it settles, so an entry still present at drop is a wait nobody
/// answered: the resolver future was dropped with the runtime on a fatal path.
/// Draining the map here is what makes a gate's terminal record unconditional —
/// a plugin that saw the request always sees its resolution.
pub(crate) struct GateTeardown {
    pending: PendingPermissions,
    dispositions: DispositionsTx,
    facts: FactsTx,
}

impl GateTeardown {
    /// Hold the map this guard drains, and the two concerns it publishes on.
    pub(crate) fn new(
        pending: PendingPermissions,
        dispositions: DispositionsTx,
        facts: FactsTx,
    ) -> Self {
        Self {
            pending,
            dispositions,
            facts,
        }
    }
}

impl Drop for GateTeardown {
    fn drop(&mut self) {
        let abandoned: Vec<String> = self
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain()
            .map(|(request_id, _sender)| request_id)
            .collect();
        for request_id in abandoned {
            log::warn!(
                "permission gate {request_id} was still open at teardown: settling it as cancelled"
            );
            settle_permission(
                &self.dispositions,
                &self.facts,
                PermissionRecord::Cancelled {
                    request_id: RequestId::from_minted(request_id),
                    rule_identity: String::default(),
                },
            );
        }
    }
}

// region:    --- Tests

#[cfg(test)]
#[path = "../../../test/conversation/state/permission/state.rs"]
mod permission_state_test;

#[cfg(test)]
#[path = "../../../test/conversation/state/permission/teardown.rs"]
mod permission_teardown_test;

// endregion: --- Tests
