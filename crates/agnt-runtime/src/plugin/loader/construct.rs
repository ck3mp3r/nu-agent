//! The host's constructor: a session over `cwd` with nothing loaded yet.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::bus::Bus;
use crate::config::PluginConfig;
use crate::plugin::engine::ToolGate;
use crate::types::ToolServerHandle;

use super::super::events::PluginLifecycle;
use super::super::host::DisplayContext;
use super::super::on_prompt::PluginPromptFilters;
use super::super::preview::PluginPreviews;
use super::PluginHost;

// region:    --- PluginHost: Constructors

impl PluginHost {
    /// A host over `cwd` with no plugin loaded yet.
    ///
    /// `config` is the session's resolved configuration: the engines the host
    /// builds for its plugins answer the host bridges from it.
    ///
    /// The engine is built by `PluginHost::load`, the one call that needs it: a
    /// session whose plugin directory holds no plugin pays for no Nushell state
    /// at all.
    pub fn new(
        cwd: impl Into<PathBuf>,
        tool_server_handle: ToolServerHandle,
        bus: Bus,
        config: PluginConfig,
    ) -> Self {
        Self {
            cwd: cwd.into(),
            tool_server_handle,
            config,
            cancel: Some(bus.cancel().subscribe()),
            facts: bus.facts().clone(),
            summary: Vec::new(),
            bus,
            tool_gate: ToolGate::new(),
            engine: None,
            prompt: PluginPromptFilters::default(),
            lifecycle: PluginLifecycle::default(),
            commands: BTreeMap::new(),
            previews: PluginPreviews::default(),
            session_observer: None,
            display: DisplayContext::default(),
            agents_dir: PathBuf::new(),
        }
    }

    /// The display context the host's engines answer `agent-config` from.
    ///
    /// A host the session's load runs on takes the session's own handle, so the
    /// engines it builds read the width and the palette the surface publishes
    /// into the handle it took before the load landed.
    pub(crate) fn with_display(mut self, display: DisplayContext) -> Self {
        self.display = display;
        self
    }

    /// The persona directory the host bridges answer `personas` from.
    ///
    /// The runtime resolves it ([`Paths::agents_dir`](crate::config::Paths::agents_dir))
    /// and hands it here, so a plugin script reads the personas the session can
    /// spawn without resolving the config-home ladder itself. Unset, the bridges
    /// answer no persona.
    pub(crate) fn with_agents_dir(mut self, agents_dir: impl Into<PathBuf>) -> Self {
        self.agents_dir = agents_dir.into();
        self
    }
}

// endregion: --- PluginHost: Constructors
