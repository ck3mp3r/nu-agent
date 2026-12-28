use std::collections::BTreeMap;
use std::sync::Arc;

use agnt_kernel::plugin::PluginCommand;

use crate::conversation::runtime::PendingPermissions;

/// The plugin moments a surface drives, at the two ends of its session.
///
/// A surface calls [`Self::load_plugins`] once its runtime exists and before it
/// dispatches a turn, and [`Self::shutdown_plugins`] as the session's last call.
/// The load installs the plugins a config declares and takes the catalog the
/// turn dispatches on; the shutdown gives the session's queued observations
/// their bounded moment. Neither can fail, because a plugin observes and never
/// writes: its failures are logged, and the session runs on.
///
/// [`Self::observe_agent_events`] is the third moment, and the only one a surface
/// owns because it owns the channel: the process-wide agent lifecycle is created
/// at mode entry, before any session, so the session's plugins subscribe to it
/// here rather than inside the session's bus.
///
/// The two classes end in a fixed order: [`Self::observe_session_events`] hands
/// the surface the session-class task, so an exit drains the beats queued behind
/// the session's own turn before it publishes the agent stop.
pub trait PluginSession {
    /// Install the session's plugins, then take the catalog the turn dispatches on.
    fn load_plugins(&mut self) -> impl Future<Output = ()> + Send;

    /// Take the session-class observer task, so the surface drains it before the
    /// agent stop it publishes.
    ///
    /// The task belongs to the session's bus, which the runtime owns: the host
    /// spawns it with the load, and this call hands it out. Answers `None` when
    /// the session loaded no plugin that declared a session-class capability.
    fn observe_session_events(&mut self) -> Option<crate::plugin::observer::SessionObserver>;

    /// Subscribe the session's plugins to the process-wide agent channel.
    ///
    /// Answers the observer task, or `None` when the session loaded no plugin
    /// that declared an agent-class capability.
    fn observe_agent_events(
        &self,
        agent_tx: &crate::bus::AgentTx,
    ) -> Option<tokio::task::JoinHandle<()>>;

    /// End the session: give the session's queued observations their bounded moment.
    fn shutdown_plugins(&mut self) -> impl Future<Output = ()> + Send;

    /// The session's plugin load summary: one record per plugin the host loaded
    /// or skipped, in load order.
    ///
    /// The facts concern replays nothing to a subscriber that attaches after the
    /// publish, and the load runs before any surface subscribes, so a surface
    /// seeds its plugin view from this summary rather than from the ring.
    fn plugin_summary(&self) -> Vec<crate::bus::FactRecord>;

    /// The plugins the session's plugin directory declared, in load order.
    ///
    /// Read before the first frame: each name is a plugin the session shows as
    /// loading until a fact resolves it. A session that declares none answers
    /// nothing, and so does a runtime that never scanned a plugin directory.
    fn plugin_declared_names(&self) -> Vec<String> {
        Vec::new()
    }

    /// The session's slash command registry: every command its plugins declared,
    /// keyed by the name a surface renders with a `/`.
    ///
    /// The snapshot is what a surface needs to offer and dispatch one, so it is
    /// read here instead of through the host: the registry does not change after
    /// the load, and the loop takes it once when it starts. A runtime whose
    /// plugins declare no command answers an empty registry.
    fn plugin_commands(&self) -> Arc<BTreeMap<String, PluginCommand>> {
        Arc::default()
    }
}

/// The composition-time choice a surface makes about its runtime.
///
/// Settled before the first turn and never changed during a run: which decision
/// source the permission gate asks. It lives on a trait so a surface's mode
/// functions can configure the runtime without naming the aggregate it was
/// composed into.
pub trait DecisionSource {
    fn with_decision_source(self, resolver: Option<PendingPermissions>) -> Self;
}

/// The runtime facts a surface reads before it drives a turn.
///
/// Separate from [`CoreRuntime`](crate::protocol::contracts::CoreRuntime)
/// on purpose: the loop's doubles implement a turn and nothing else, and a
/// supertrait here would make every one of them stub seven capabilities it
/// never calls (ARCH-7).
pub trait RuntimeAccess {
    /// The resolved application paths.
    fn paths(&self) -> &crate::config::Paths;

    /// The agent snapshot this session publishes its identity from.
    fn agent_context(&self) -> &crate::agent_context::AgentContext;

    /// The shared cancellation bus, cloned for a turn or a surface.
    fn bus_handle(&self) -> crate::bus::Bus;

    /// The provider serving this runtime.
    fn provider_name(&self) -> &str;

    /// The model serving this runtime.
    fn model(&self) -> &str;

    /// The session working directory the MCP servers were configured against.
    fn mcp_caller_cwd(&self) -> Option<&std::path::Path>;

    /// The MCP servers' lifecycle projection.
    fn mcp_lifecycle_projection(&self) -> &[crate::tools::mcp::runtime::McpServerLifecycle];

    /// The personas an agent switch can pick from.
    fn available_agent_summaries(&self) -> &[crate::protocol::persona::PersonaSummary];

    /// The active agent's identity line, when one is configured.
    fn agent_identity(&self) -> Option<&str>;

    /// The active agent's icon, when one is configured.
    fn agent_icon(&self) -> Option<&str>;

    /// The plugin configuration this runtime started from.
    fn startup_plugin_config(&self) -> Option<&crate::config::PluginConfig>;

    /// The session's display context: the viewport width and the resolved
    /// palette a plugin's render reads.
    ///
    /// A cloned handle shares the session's cells, so the surface that takes it
    /// here publishes the width its terminal reports and the palette it resolved,
    /// and every `agent-config` read answers the last publish.
    fn display_context(&self) -> crate::plugin::DisplayContext;

    /// The session's preview refresh entry: the pending cards whose plugin tool
    /// opts into `redraw`, re-rendered by the plugin's own preview command.
    ///
    /// A surface names the calls it holds; the entry answers only the ones whose
    /// tool declared `redraw`, so a surface reads no manifest and learns no
    /// preview type.
    fn preview_refresher(&self) -> crate::plugin::PreviewRefresher;

    /// The fresh models.dev catalog over the held provider blocks.
    ///
    /// A surface reads this when a picker opens, so a model the cache file
    /// gained or re-priced since startup is offered as the file has it now.
    /// Answers nothing for a runtime that carries no configuration snapshot.
    /// The read is never an error: a cache it cannot use falls back to the
    /// catalog the held snapshot carries, so the answer is always drawable.
    fn fresh_model_catalog(&self) -> Vec<crate::protocol::picker::ModelPickerOption> {
        Vec::new()
    }

    /// Spawn a future on the runtime's tokio runtime.
    ///
    /// The member exists so a mode that drives a turn through these seams never
    /// names the aggregate to reach the tokio handle it owns. Its production
    /// callers are `DrainLanes::spawn`, the headless standing log's drain, and
    /// `TranscriptLanes::spawn`, the TTY transcript's; the aggregate's impl is
    /// one delegate to the inherent twin.
    fn spawn<F>(&self, future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static;
}

/// The gate channels a surface hands its runtime.
///
/// A surface that answers its own cards owns both ends of the gate: it draws the
/// ask the runtime publishes and settles the decision the user chose. Handing
/// them over is a composition-time choice — made before the surface's first turn
/// and never changed during a run — and it lives on a trait so a mode's functions
/// configure the runtime without naming the aggregate it was composed into.
pub trait GateChannelSource {
    /// Take the gate's channel ends, or hand them back with `None`.
    ///
    /// `None` restores the pre-determined policy, where an `ask` resolves to
    /// deny: a run with no one to answer a card opens none.
    fn set_gate_channels(&mut self, channels: Option<crate::hook::GateChannels>);
}
