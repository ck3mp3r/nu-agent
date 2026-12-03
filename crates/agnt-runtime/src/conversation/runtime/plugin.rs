//! The runtime's plugin session: the load, the two observation seams, and the
//! shutdown.

use tokio::task::JoinHandle;

use super::super::managers::{MultiAgentManager, PersonaManager, ProviderManager, ToolManager};
use super::AgentRuntime;
use crate::conversation::managers::SessionManager;
use crate::plugin::observer::SessionObserver;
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
