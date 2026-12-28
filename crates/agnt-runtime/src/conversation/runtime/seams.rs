//! The contract seams the composed production runtime implements.

// region:    --- Seams

use std::collections::BTreeMap;
use std::sync::Arc;

use tokio::task::JoinHandle;

use agnt_kernel::bus::AgentTx;
use agnt_kernel::plugin::PluginCommand;

use super::AgentConversationRuntime;
use super::PendingPermissions;
use crate::conversation::state::permission::GateTeardown;
use crate::plugin::observer::SessionObserver;

impl crate::conversation::contracts::DecisionSource for AgentConversationRuntime {
    /// Set the permission decision source of the composed runtime.
    ///
    /// `Some` installs the interactive surface's bridge: the gate publishes a
    /// request and parks the call until the surface answers on the map. `None`
    /// keeps the pre-determined policy, where `ask` resolves to deny.
    fn with_decision_source(self, resolver: Option<PendingPermissions>) -> Self {
        let gate_teardown = resolver.as_ref().map(|pending| {
            GateTeardown::new(
                Arc::clone(pending),
                self.bus.dispositions().clone(),
                self.bus.facts().clone(),
            )
        });
        Self {
            interactive_pending: resolver,
            _gate_teardown: gate_teardown,
            ..self
        }
    }
}

impl crate::conversation::contracts::RuntimeAccess for AgentConversationRuntime {
    fn paths(&self) -> &crate::config::Paths {
        Self::paths(self)
    }

    fn agent_context(&self) -> &crate::agent_context::AgentContext {
        Self::agent_context(self)
    }

    fn bus_handle(&self) -> crate::bus::Bus {
        Self::bus_handle(self)
    }

    fn provider_name(&self) -> &str {
        Self::provider_name(self)
    }

    fn model(&self) -> &str {
        Self::model(self)
    }

    fn mcp_caller_cwd(&self) -> Option<&std::path::Path> {
        Self::mcp_caller_cwd(self)
    }

    fn mcp_lifecycle_projection(&self) -> &[crate::tools::mcp::runtime::McpServerLifecycle] {
        Self::mcp_lifecycle_projection(self)
    }

    fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary] {
        Self::available_agent_summaries(self)
    }

    fn agent_identity(&self) -> Option<&str> {
        Self::agent_identity(self)
    }

    fn agent_icon(&self) -> Option<&str> {
        Self::agent_icon(self)
    }

    fn startup_plugin_config(&self) -> Option<&crate::config::PluginConfig> {
        Self::startup_plugin_config(self)
    }

    fn display_context(&self) -> crate::plugin::DisplayContext {
        self.plugin_host.display()
    }

    fn preview_refresher(&self) -> crate::plugin::PreviewRefresher {
        self.plugin_host.preview_refresher()
    }

    fn fresh_model_catalog(&self) -> Vec<crate::protocol::picker::ModelPickerOption> {
        crate::catalog::PickerCatalogSource::picker_catalog(self).list_models()
    }

    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.spawn(future)
    }
}

impl crate::conversation::contracts::GateChannelSource for AgentConversationRuntime {
    /// Hand the runtime the gate's two ends, or take them back with `None`.
    ///
    /// `Some` installs the surface's channels: the turn's permission resolver
    /// publishes the card on the ask end and waits for the record the surface
    /// settles on the answer end. `None` keeps the pre-determined policy, where
    /// `ask` resolves to deny.
    fn set_gate_channels(&mut self, channels: Option<crate::hook::GateChannels>) {
        self.gate_channels = channels;
    }
}

impl crate::conversation::contracts::PluginSession for AgentConversationRuntime {
    async fn load_plugins(&mut self) {
        Self::load_plugins(self).await
    }

    fn observe_agent_events(&self, agent_tx: &AgentTx) -> Option<JoinHandle<()>> {
        Self::observe_agent_events(self, agent_tx)
    }

    fn observe_session_events(&mut self) -> Option<SessionObserver> {
        Self::observe_session_events(self)
    }

    async fn shutdown_plugins(&mut self) {
        Self::shutdown_plugins(self).await
    }

    fn plugin_summary(&self) -> Vec<crate::bus::FactRecord> {
        self.plugin_host.summary().to_vec()
    }

    fn plugin_declared_names(&self) -> Vec<String> {
        Self::plugin_declared_names(self).to_vec()
    }

    fn plugin_commands(&self) -> Arc<BTreeMap<String, PluginCommand>> {
        Arc::new(self.plugin_host.commands().clone())
    }
}

// endregion: --- Seams
