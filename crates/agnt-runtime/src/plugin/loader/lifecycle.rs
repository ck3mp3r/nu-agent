//! The host's lifetime: loading every plugin's parts, and ending the session in
//! the one order the two observer classes have.

use std::path::Path;

use agnt_kernel::bus::AgentTx;
use tokio::task::JoinHandle;

use crate::agent_context::AgentContext;
use crate::bus::FactRecord;

use super::super::discovery::discover_plugins;
use super::super::events::PluginLifecycle;
use super::super::observer::{
    ObserverStop, PLUGIN_DRAIN_TIMEOUT, SessionObserver, spawn_agent, spawn_session,
};
use super::super::on_prompt::PluginPromptFilters;
use super::PluginHost;
use super::plugin::plugin_name;

// region:    --- PluginHost: Load and shutdown

impl PluginHost {
    /// Load every plugin `plugins_dir` holds, and install what each one declares.
    ///
    /// `plugins_dir` is the directory discovery scans: every subdirectory holding
    /// a `mod.nu` is one plugin. Nothing is loaded when it holds none.
    ///
    /// A plugin that cannot be loaded is logged and skipped; one that loads is
    /// logged too, with its name, version, tool count and capability count. Each
    /// is read in an engine of its own, and the cancel channel is wired to every
    /// one in the same step, so a cancel reaches a plugin evaluation in flight.
    ///
    /// The session-class observer is the last step, so it folds the bus into the
    /// handlers this call installed rather than into an empty list.
    ///
    /// `agent_context` is the session's snapshot: the observer reads the identity
    /// from it at each dispatch, so the records it delivers name the persona and
    /// model the session runs as then.
    pub(crate) async fn load(&mut self, plugins_dir: &Path, agent_context: AgentContext) {
        let plugins = discover_plugins(plugins_dir);
        if plugins.is_empty() {
            return;
        }
        let engine = match self.plugin_engine() {
            Ok(engine) => engine,
            Err(error) => {
                log::error!(
                    "the plugin engine could not be built; the session runs no plugins: {error}"
                );
                return;
            }
        };
        self.engine = Some(engine);
        self.watch_cancel();

        let mut prompt = Vec::new();
        let mut lifecycle = Vec::new();
        for plugin in plugins {
            match self.load_plugin(&plugin).await {
                Ok(loaded) => {
                    prompt.extend(loaded.prompt);
                    lifecycle.extend(loaded.lifecycle);
                    for command in loaded.commands {
                        self.commands.insert(command.name.clone(), command);
                    }
                }
                Err(error) => {
                    log::warn!("the plugin at `{}` was skipped: {error}", plugin.display());
                    self.retain_and_publish(FactRecord::PluginSkipped {
                        name: plugin_name(&plugin),
                        error,
                    });
                }
            }
        }
        self.prompt = PluginPromptFilters::new(prompt);
        self.lifecycle = PluginLifecycle::new(lifecycle);
        self.session_observer = self.observe_session(agent_context);
    }

    /// End the session: the session-class observer delivers what is queued and
    /// ends, bounded by [`PLUGIN_DRAIN_TIMEOUT`](super::super::observer::PLUGIN_DRAIN_TIMEOUT).
    ///
    /// A surface that took the task ([`PluginHost::take_session_observer`]) drains it
    /// itself, and this call then has nothing to wait for. A session with no
    /// lifecycle handler pays nothing.
    pub(crate) async fn shutdown(&mut self) {
        if let Some(observer) = self.session_observer.take() {
            let deadline = tokio::time::Instant::now() + PLUGIN_DRAIN_TIMEOUT;
            observer.drain(deadline).await;
        }
    }

    /// Take the session-class observer task, so a surface can drain it before it
    /// publishes the agent stop.
    ///
    /// `None` when no plugin declared a session-class capability.
    pub(crate) fn take_session_observer(&mut self) -> Option<SessionObserver> {
        self.session_observer.take()
    }

    /// Subscribe the session's plugins to the process-wide agent channel.
    ///
    /// `agent_context` is the session's snapshot: the observer reads the identity
    /// from it at each dispatch, so the records it delivers name the persona and
    /// model the session runs as then.
    ///
    /// Answers the observer task so the surface that owns the channel can drain
    /// it at exit, or `None` when no plugin declared an agent-class capability:
    /// the zero-handler case spawns nothing.
    pub(crate) fn observe_agent(
        &self,
        agent_tx: &AgentTx,
        agent_context: AgentContext,
    ) -> Option<JoinHandle<()>> {
        if self.lifecycle.is_empty() {
            return None;
        }
        Some(spawn_agent(
            agent_tx,
            self.lifecycle.clone(),
            self.cwd.clone(),
            agent_context,
        ))
    }
}

// endregion: --- PluginHost: Load and shutdown

// region:    --- Support

impl PluginHost {
    /// Spawn the session-class observer over the session's own bus.
    ///
    /// The task holds a copy of the handler list, so the host keeps its own for
    /// the moments it still owns. `agent_context` travels with it for the same
    /// reason it travels with the agent-class one: a record names no identity of
    /// its own, so the observer reads the snapshot at each dispatch.
    ///
    /// Answers the observer task so the host can drain it at exit, or `None` when
    /// no plugin declared a session-class capability: the zero-handler case
    /// spawns nothing.
    fn observe_session(&self, agent_context: AgentContext) -> Option<SessionObserver> {
        if self.lifecycle.is_empty() {
            return None;
        }
        let stop = ObserverStop::default();
        let task = spawn_session(
            self.bus.stream(),
            self.bus.dispositions(),
            self.bus.lifecycle(),
            self.lifecycle.clone(),
            self.cwd.clone(),
            agent_context,
            stop.clone(),
        );
        Some(SessionObserver::new(stop, task))
    }
}

// endregion: --- Support
