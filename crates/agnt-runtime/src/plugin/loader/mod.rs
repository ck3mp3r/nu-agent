//! The plugin host: the composition root that turns a session's plugin
//! directories into tools, prompt filters and lifecycle subscriptions.
//!
//! This is the one place the layers meet. The config resolves the plugin
//! directory ([`PluginsConfig::resolve_dir`]), discovery names the subdirectories
//! holding a plugin script ([`discover_plugins`]), the session's engine reads
//! each one's declaration, the declaration checks the
//! manifest against the commands the script defines ([`PluginDeclaration`]), and
//! the host hands each declared part to the seam that serves it: a declared tool
//! becomes a dynamic tool on the session's tool server, `on_prompt` becomes a
//! prompt filter ([`crate::plugin::on_prompt`]), and each lifecycle capability
//! becomes one handler on the session's lifecycle list
//! ([`crate::plugin::events`]).
//!
//! Nothing downstream reads a script again. The manifest is read once, at load
//! time, and every seam reads what the host recorded.
//!
//! Delivery is the observer's ([`crate::plugin::observer`]). Every lifecycle
//! notification a plugin declares is folded from a channel — the session's own
//! bus for the seventeen session-class events, the process-wide agent channel for
//! `on_agent_started` and `on_agent_stopped` — so neither loading the plugins nor
//! ending the session dispatches one. The host spawns the session-class observer
//! as its last load step, once every handler is on the list it folds into.
//!
//! Fail-open is the load contract. A plugin whose entry does not resolve, whose
//! script does not parse, whose manifest does not check, or whose tool name the
//! catalog refuses is logged and skipped; the remaining plugins load. A handler
//! that fails is the same kind of event: logged, and the session runs on.
//!
//! The host's own work is split by the moment it happens: `construct` builds it,
//! `lifecycle` loads the plugins and ends the session, `accessors` answers what a
//! surface reads, `plugin` loads one plugin and its parts, and `source` is the
//! engine's declaration source.

// region:    --- Modules

mod accessors;
mod background;
mod construct;
mod lifecycle;
mod plugin;
mod source;

pub(crate) use background::spawn_plugin_load;
pub use background::{PluginLoadSignal, PluginLoadSource, PluginLoadTarget, settle_plugin_load};
pub(crate) use plugin::plugin_name;

use std::collections::BTreeMap;
use std::path::PathBuf;

use agnt_kernel::plugin::PluginCommand;

use crate::bus::{Bus, CancelRx, FactRecord, FactsTx};
use crate::config::PluginConfig;
use crate::types::ToolServerHandle;

use super::PluginEngine;
use super::engine::ToolGate;
use super::events::{LifecycleEvent, PluginLifecycle, ScriptLifecycleHandler};
use super::host::DisplayContext;
use super::observer::SessionObserver;
use super::on_prompt::{PluginPromptFilters, ScriptPromptHandler};
use super::preview::PluginPreviews;

// endregion: --- Modules

// region:    --- Types

/// Stands the turn's interrupt down when the turn's scope exits.
///
/// A cancelled turn answers while the plugin tool call it started — and the
/// `exec` child that call started — are still running, so clearing the flag at
/// the scope exit would disarm the very kill the cancel raised. The guard asks
/// the [`ToolGate`] to stand the flag down instead: cleared now when nothing of
/// the turn's is in flight, otherwise left to the last call still running.
///
/// The guard is a keep-alive owner: nothing reads it, its `Drop` is the point.
pub(crate) struct ToolsInterruptGuard {
    gate: ToolGate,
}

impl ToolsInterruptGuard {
    /// Take the guard over `gate`.
    pub(crate) fn new(gate: ToolGate) -> Self {
        Self { gate }
    }
}

impl Drop for ToolsInterruptGuard {
    fn drop(&mut self) {
        self.gate.turn_exit();
    }
}

/// The session's plugin host: the plugins it loaded and the seams they feed.
///
/// One host per session. A host whose engine could not be built loads no plugin
/// and evaluates nothing, which is why [`PluginHost::evaluator`] always answers:
/// a session without plugins still needs an evaluator its closure tools consult.
pub struct PluginHost {
    cwd: PathBuf,
    tool_server_handle: ToolServerHandle,
    /// The session's resolved configuration: what the host bridges answer a
    /// plugin script from, and the deadline a handler is bounded by. Every
    /// engine the host builds carries it, so a plugin reads the settings the
    /// session resolved rather than an empty default.
    config: PluginConfig,
    /// The session's bus: the two concerns the observer folds, and the cancel
    /// channel the host watches.
    bus: Bus,
    /// The session's cancel channel, taken once at construction: the host needs
    /// cancellation, not the bus, and subscribing first is the contract a
    /// cancellation signal is published under.
    cancel: Option<CancelRx>,
    /// The session's facts concern: one snapshot per plugin, published as the
    /// plugin loads or is skipped, so a surface folds what is active from the
    /// same place it folds the rest of the kernel state.
    facts: FactsTx,
    /// The load summary: one record per plugin, in load order, retained as the
    /// plugin loads or is skipped.
    ///
    /// Retained because the facts concern holds nothing for a subscriber that
    /// attaches after the publish: the load runs before any surface subscribes,
    /// so a surface seeds its plugin view from this summary instead.
    summary: Vec<FactRecord>,
    /// The turn's interrupt gate: the source of the tool evaluations' `Signals`,
    /// kept here so a cancel reaches every plugin tool call in flight.
    ///
    /// Turn-scoped, unlike the rest of the host: `watch_cancel` sets the flag so a
    /// running plugin tool's managed `exec` can kill its process group, and the
    /// turn's [`ToolsInterruptGuard`] stands it down at the turn's scope exit —
    /// clearing it then if the turn's own calls are done, or leaving the clear to
    /// the last of them. The handler evaluations — the beats a turn settles — run
    /// under a flag of their own that nothing sets, so no cancel reaches one.
    tool_gate: ToolGate,
    /// The session's own engine: the one [`PluginHost::evaluator`] hands the
    /// runtime, and the state a plugin session's closures evaluate on.
    ///
    /// Each plugin is read in an engine of its own (see [`PluginHost::plugin_engine`]),
    /// because a plugin's script declares fixed command names: two plugins in one
    /// state would overwrite each other's handlers. Those engines are held by the
    /// handlers and tools built from them.
    engine: Option<PluginEngine>,
    prompt: PluginPromptFilters,
    lifecycle: PluginLifecycle,
    /// The session's slash command registry: every command the loaded plugins
    /// declared, keyed by the name the surface renders with a `/`.
    ///
    /// The kernel's own data, cloned at registration: a surface lists the commands
    /// the session holds without reading a script.
    commands: BTreeMap<String, PluginCommand>,
    /// The pre-gate card producers the loaded plugins declare, keyed by tool name:
    /// one entry per tool whose manifest names a `preview` command.
    ///
    /// The permission resolver holds a clone and asks for a tool's card before it
    /// enforces authorization, so the card is the plugin's own rendering of the
    /// arguments the model passed.
    previews: PluginPreviews,
    /// The session-class observer task, when a plugin declared a session-class
    /// capability: the exit order drains it before the agent stop.
    session_observer: Option<SessionObserver>,
    /// The session's display context: the viewport width and the resolved palette
    /// every engine the host builds answers `agent-config` from.
    ///
    /// The surface clones this handle and keeps it current, so a plugin reading
    /// `agent-config` renders for the terminal it is drawing into rather than for
    /// the one the session started on.
    display: DisplayContext,
    /// The session's resolved persona directory: what every engine the host builds
    /// answers `agent-config personas` from.
    ///
    /// The runtime owns the paths and hands the directory here, because the plugin
    /// script cannot re-resolve the config-home ladder (its overrides are env
    /// variables) on its own.
    agents_dir: PathBuf,
}

/// What one loaded plugin contributes to the session's seams.
struct LoadedPlugin {
    prompt: Vec<ScriptPromptHandler>,
    lifecycle: Vec<(LifecycleEvent, ScriptLifecycleHandler)>,
    /// The commands this plugin registered, in declaration order.
    commands: Vec<PluginCommand>,
}

// endregion: --- Types

// region:    --- Tests

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../../test/plugin/loader.rs"]
mod loader_test;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../../test/plugin/loader/background.rs"]
mod loader_background_test;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../../test/plugin/loader/commands.rs"]
mod loader_commands_test;

#[cfg(all(test, feature = "plugin-nu"))]
#[path = "../../../test/plugin/loader/tool_error.rs"]
mod loader_tool_error_test;

// endregion: --- Tests
