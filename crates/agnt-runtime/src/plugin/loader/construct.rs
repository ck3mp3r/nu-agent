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
    /// The engine is built by [`PluginHost::load`], the one call that needs it: a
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
        }
    }
}

// endregion: --- PluginHost: Constructors
