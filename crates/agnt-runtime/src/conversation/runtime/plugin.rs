//! The runtime's plugin session: the load, the two observation seams, and the
//! shutdown.

use tokio::task::JoinHandle;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::conversation::managers::SessionManager;
use crate::plugin::observer::SessionObserver;
use crate::plugin::{
    PluginHost, PluginLoadSignal, PluginLoadSource, PluginLoadTarget, plugin_name,
};
use agnt_kernel::bus::AgentTx;

// region:    --- Plugin session

impl<Prov, Tools, Sess, Persona, Multi> AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager<
            InnerMemory = crate::session::CachedMemory,
            Memory = crate::conversation::state::memory::MemoryOf,
        >,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Install the session's plugins, then take the catalog the turn dispatches on.
    ///
    /// The order is the loader's contract: a plugin registers its tools into the
    /// tool server while it loads, so the catalog is read after the load, and the
    /// tools a discovered plugin declares reach the turn. A directory that holds no
    /// plugin leaves the catalog exactly as composed.
    ///
    /// The directory resolves in this order, highest first: the `--plugin-path`
    /// flag, `AGENT_PLUGIN_PATH`, `[plugins].path`, then the config directory's
    /// own `plugins` subdirectory.
    ///
    /// The load is fail-open: the host logs and skips a plugin that cannot load,
    /// so the session runs with the plugins that did. Nothing here can fail a
    /// session, so the seam answers nothing.
    pub async fn load_plugins(&mut self) {
        let Some(config) = self.provider.startup_plugin_config() else {
            return;
        };
        let plugins_dir = config.plugins.resolve_dir(
            self.paths.config_dir(),
            self.provider.provider_config().plugin_path.as_deref(),
        );
        self.plugin_host
            .load(&plugins_dir, self.agent_context.clone())
            .await;
        self.tools
            .adopt_registered(self.tool_server_handle.snapshot().definitions());
    }

    /// Start the session's plugin load off the startup path, answering the
    /// channel the loaded host arrives on.
    ///
    /// The load runs on a host of its own, built over the session's own
    /// directories, bus, tool server and display context: the host that lands is
    /// the session's host from then on, so the width and the palette the surface
    /// publishes into the display handle it took before the load landed reach the
    /// engines the load built.
    ///
    /// The directory resolves where [`Self::load_plugins`] resolves it. A session
    /// with no resolved plugin config scans no directory: its signal fires at
    /// once with the host unchanged, so a mode that waits for the load never
    /// waits for one that will not come.
    ///
    /// The plugins the directory declares are recorded here, in the order the
    /// load takes them: a surface shows them as loading until the load resolves
    /// each one.
    pub fn spawn_plugin_load(&mut self) -> PluginLoadSignal {
        let plugin_config = self.provider.startup_plugin_config().cloned();
        let plugins_dir = plugin_config.as_ref().map(|config| {
            config.plugins.resolve_dir(
                self.paths.config_dir(),
                self.provider.provider_config().plugin_path.as_deref(),
            )
        });
        self.plugin_declared = plugins_dir
            .as_deref()
            .map(|dir| {
                crate::plugin::discovery::discover_plugins(dir)
                    .iter()
                    .map(|plugin| plugin_name(plugin))
                    .collect()
            })
            .unwrap_or_default();
        let host = PluginHost::new(
            self.cwd.clone(),
            self.tool_server_handle.clone(),
            self.bus.clone(),
            plugin_config.unwrap_or_default(),
        )
        .with_agents_dir(self.paths.agents_dir.clone())
        .with_display(self.plugin_host.display());

        crate::plugin::spawn_plugin_load(host, plugins_dir, self.agent_context.clone())
    }

    /// The plugins the session's plugin directory declared, in load order.
    ///
    /// Read once, when the load is spawned: each name is a plugin the session's
    /// surface shows as loading until the load resolves it.
    pub fn plugin_declared_names(&self) -> &[String] {
        &self.plugin_declared
    }

    /// Subscribe the session's plugins to the process-wide agent channel.
    ///
    /// The session's own events already ride its bus; the two agent-class
    /// notifications do not, because the process starts and stops once while
    /// sessions come and go. The session's snapshot travels with the
    /// subscription, because a process-wide record carries no identity of its
    /// own: the observer reads the persona and model from it at each dispatch.
    ///
    /// Answers the observer task, or `None` when no plugin declared an
    /// agent-class capability: the zero-handler case spawns nothing.
    pub fn observe_agent_events(&self, agent_tx: &AgentTx) -> Option<JoinHandle<()>> {
        self.plugin_host
            .observe_agent(agent_tx, self.agent_context.clone())
    }

    /// Take the session-class observer task, so a surface drains the session's
    /// own beats before it publishes the process-wide agent stop.
    ///
    /// Answers the observer task, or `None` when no plugin declared a
    /// session-class capability.
    pub fn observe_session_events(&mut self) -> Option<SessionObserver> {
        self.plugin_host.take_session_observer()
    }

    /// End the session: the session's observer delivers what is queued and ends,
    /// bounded by the drain deadline, before the process exits.
    pub async fn shutdown_plugins(&mut self) {
        self.plugin_host.shutdown().await;
    }
}

// endregion: --- Plugin session

// region:    --- PluginLoadTarget

impl<Prov, Tools, Sess, Persona, Multi> PluginLoadTarget
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Take the host the load ran on as the session's host, then take the
    /// catalog the turn dispatches on: the load registered its tools on the tool
    /// server, so the catalog is read after the install, the way the awaited load
    /// reads it.
    fn install_plugin_host(&mut self, host: PluginHost) {
        self.plugin_host = host;
        self.tools
            .adopt_registered(self.tool_server_handle.snapshot().definitions());
    }

    fn defer_plugin_load(&mut self, load: PluginLoadSignal) {
        if self.plugin_load.replace(load).is_some() {
            log::warn!("the session already kept a plugin load; the later signal replaces it");
        }
    }
}

// endregion: --- PluginLoadTarget

// region:    --- PluginLoadSource

impl<Prov, Tools, Sess, Persona, Multi> PluginLoadSource
    for AgentRuntime<Prov, Tools, Sess, Persona, Multi>
where
    Prov: ProviderManager,
    Tools: ToolManager,
    Sess: SessionManager,
    Persona: PersonaManager,
    Multi: MultiAgentManager,
{
    /// Hand the loop the load the session kept, so the gate holds prompts until
    /// the host lands. A session that already settled its load in the startup
    /// path has none left to give.
    fn take_plugin_load(&mut self) -> Option<PluginLoadSignal> {
        self.plugin_load.take()
    }
}

// endregion: --- PluginLoadSource
