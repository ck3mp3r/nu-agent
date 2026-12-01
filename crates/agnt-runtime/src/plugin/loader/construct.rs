//! The host's constructor: a session over `cwd` with nothing loaded yet.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::bus::Bus;
use crate::config::PluginConfig;
use crate::types::ToolServerHandle;

use super::super::events::PluginLifecycle;
use super::super::on_prompt::PluginPromptFilters;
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
            interrupt: Arc::new(AtomicBool::new(false)),
            engine: None,
            prompt: PluginPromptFilters::default(),
            lifecycle: PluginLifecycle::default(),
            session_observer: None,
        }
    }
}

// endregion: --- PluginHost: Constructors
