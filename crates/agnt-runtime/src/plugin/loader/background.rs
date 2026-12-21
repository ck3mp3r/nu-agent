//! The background plugin load seam: the load runs off the startup path on a host
//! of its own and leaves that host on a one-slot channel, so the first frame
//! paints while the plugins load and the loaded host joins the runtime before the
//! first turn.

use std::path::PathBuf;

use tokio::sync::mpsc;

use crate::agent_context::AgentContext;

use super::PluginHost;

// region:    --- Constants

/// Capacity of the channel the background load leaves its host on: one load per
/// session, one completion.
const PLUGIN_LOAD_CAPACITY: usize = 1;

// endregion: --- Constants

// region:    --- Types

/// The completion signal of a session's plugin load: the host the load ran on,
/// sent once when the load ends.
///
/// The load is fail-open, so the host always arrives: loaded with every plugin
/// the directory holds, loaded with the ones that could load, or unchanged when
/// the directory holds none. An empty signal means the load task ended without
/// sending, which the settle logs.
pub type PluginLoadSignal = mpsc::Receiver<PluginHost>;

/// Where a mode's plugin load lands.
///
/// A mode that runs its turn outside a draw loop installs the loaded host before
/// its first turn, so no turn runs against a catalog that excludes a plugin
/// still loading. A mode that draws while the load runs keeps the signal, so its
/// loop folds the loaded host in.
pub trait PluginLoadTarget {
    /// Install `host`: the session's plugin host, with its load run.
    ///
    /// The default installs nothing: a runtime that carries no plugin host of
    /// its own keeps the host it was handed nothing to do with.
    fn install_plugin_host(&mut self, _host: PluginHost) {}

    /// Keep `load`'s signal for a loop that folds the loaded host in while it
    /// draws.
    fn defer_plugin_load(&mut self, _load: PluginLoadSignal) {}
}

/// The session's plugin load in flight, as the orchestrator loop sees it.
///
/// The loop takes the signal while it still owns the runtime, before its worker
/// takes it: the gate then holds prompts until the host lands, and the install
/// reaches the runtime as a worker command.
pub trait PluginLoadSource {
    /// Take the completion signal of the session's plugin load, or `None` when
    /// no load is in flight.
    fn take_plugin_load(&mut self) -> Option<PluginLoadSignal> {
        None
    }
}

// endregion: --- Types

// region:    --- Functions

/// Spawn `host`'s load of `plugins_dir` off the startup path, answering the
/// channel the loaded host arrives on.
///
/// The load is the host's own ([`PluginHost::load`]): the same loop, the same
/// fail-open, the same facts. `plugins_dir` is the directory discovery scans; a
/// session with no plugin directory to scan (`None`) loads nothing, and its
/// signal fires with the host unchanged.
pub(crate) fn spawn_plugin_load(
    host: PluginHost,
    plugins_dir: Option<PathBuf>,
    agent_context: AgentContext,
) -> PluginLoadSignal {
    let (tx, rx) = mpsc::channel(PLUGIN_LOAD_CAPACITY);

    tokio::spawn(async move {
        let mut host = host;
        if let Some(plugins_dir) = plugins_dir {
            host.load(&plugins_dir, agent_context).await;
        }
        let _ = tx.send(host).await;
    });

    rx
}

/// Fold a spawned load into the runtime: wait for the host the load ran on and
/// install it, so the first turn sees every plugin that loaded.
///
/// A signal that arrives empty means the load task ended without its host: that
/// is logged and the session runs on with the plugins it has, the way a load
/// that skipped a plugin does.
pub async fn settle_plugin_load<R: PluginLoadTarget>(runtime: &mut R, mut load: PluginLoadSignal) {
    let Some(host) = load.recv().await else {
        log::warn!("the plugin load ended without its host; the session runs without it");
        return;
    };
    runtime.install_plugin_host(host);
}

// endregion: --- Functions
