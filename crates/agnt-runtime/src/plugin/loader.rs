//! The plugin host: the composition root that turns a session's plugin
//! directories into tools, prompt filters and lifecycle subscriptions.
//!
//! This is the one place the layers meet. The config resolves the plugin
//! directory ([`PluginsConfig::resolve_dir`]), discovery names the subdirectories
//! holding a `mod.nu` ([`discover_plugins`]), the engine reads each one's
//! declaration ([`EmbeddedEngine::declarations`]), the declaration checks the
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

// region:    --- Modules

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use agnt_kernel::bus::AgentTx;
use agnt_kernel::plugin::{PluginCapability, PluginTool};
use nu_protocol::Signals;
use rig::tool::{DynamicTool, ToolExecutionError, ToolOutput};
use tokio::task::JoinHandle;

use crate::agent_context::AgentContext;
use crate::bus::{Bus, CancelEvent, CancelRx, FactRecord, FactsTx};
use crate::config::PluginConfig;
use crate::config::defaults;
use crate::session::blocking::on_pool;
use crate::tools::closure::{ClosureEvaluator, NoopEvaluator};
use crate::types::{ToolName, ToolServerHandle};

use super::declaration::{
    DeclarationError, DeclarationSource, PluginDeclaration, ScriptDeclarations,
};
use super::discovery::{MOD_SCRIPT, discover_plugins};
use super::engine::EmbeddedEngine;
use super::events::{LifecycleEvent, PluginLifecycle, ScriptLifecycleHandler};
use super::host::HostServices;
use super::observer::{PLUGIN_EXIT_PAUSE, spawn_agent, spawn_session};
use super::on_prompt::{PluginPromptFilters, ScriptPromptHandler};

// endregion: --- Modules

// region:    --- Types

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
    /// The session's interrupt flag: the source of the engine's [`Signals`], kept
    /// here so a cancel reaches every plugin evaluation in flight.
    interrupt: Arc<AtomicBool>,
    /// The session's own engine: the one [`PluginHost::evaluator`] hands the
    /// runtime, and the state a plugin session's closures evaluate on.
    ///
    /// Each plugin is read in an engine of its own (see [`Self::plugin_engine`]),
    /// because a plugin's script declares fixed command names: two plugins in one
    /// state would overwrite each other's handlers. Those engines are held by the
    /// handlers and tools built from them.
    engine: Option<EmbeddedEngine>,
    prompt: PluginPromptFilters,
    lifecycle: PluginLifecycle,
}

/// What one loaded plugin contributes to the session's seams.
struct LoadedPlugin {
    prompt: Vec<ScriptPromptHandler>,
    lifecycle: Vec<(LifecycleEvent, ScriptLifecycleHandler)>,
}

// endregion: --- Types

// region:    --- PluginHost: Constructors

impl PluginHost {
    /// A host over `cwd` with no plugin loaded yet.
    ///
    /// `config` is the session's resolved configuration: the engines the host
    /// builds for its plugins answer the host bridges from it.
    ///
    /// The engine is built by [`Self::load`], the one call that needs it: a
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
        }
    }
}

// endregion: --- PluginHost: Constructors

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
        self.observe_session(agent_context);
    }

    /// End the session: give the session-class observer the bounded moment its
    /// queued observations need before the process exits.
    ///
    /// The observer task belongs to the runtime, not to the surface, so there is
    /// no handle here to await. A session with no lifecycle handler pays nothing.
    pub(crate) async fn shutdown(&mut self) {
        if self.lifecycle.is_empty() {
            return;
        }
        tokio::time::sleep(PLUGIN_EXIT_PAUSE).await;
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

// region:    --- PluginHost: Accessors

impl PluginHost {
    /// The session's closure evaluator: the embedded engine the plugins evaluate
    /// on, or an engine that evaluates nothing when the session loaded no plugin.
    pub fn evaluator(&self) -> Arc<dyn ClosureEvaluator> {
        match &self.engine {
            Some(engine) => Arc::new(engine.clone()),
            None => Arc::new(NoopEvaluator),
        }
    }

    /// The session's prompt filters, in the order their plugins were declared.
    pub(crate) fn prompt(&self) -> &PluginPromptFilters {
        &self.prompt
    }

    /// The session's load summary: one record per plugin the host loaded or
    /// skipped, in load order.
    ///
    /// The facts concern replays nothing to a late subscriber, and the load runs
    /// before any surface subscribes, so a surface reads the summary here and
    /// seeds its plugin view from it.
    pub fn summary(&self) -> &[FactRecord] {
        &self.summary
    }
}

// endregion: --- PluginHost: Accessors

// region:    --- PluginHost: Support

impl PluginHost {
    /// Retain one plugin's outcome on the load summary, then publish the same
    /// record on the session's facts concern.
    ///
    /// One record is built and both readers see it, so a surface that seeds from
    /// the summary and one that folds the ring cannot disagree.
    fn retain_and_publish(&mut self, fact: FactRecord) {
        self.summary.push(fact.clone());
        let _ = self.facts.publish(fact);
    }

    /// Spawn the session-class observer over the session's own bus.
    ///
    /// The task holds a copy of the handler list, so the host keeps its own for
    /// the moments it still owns. `agent_context` travels with it for the same
    /// reason it travels with the agent-class one: a record names no identity of
    /// its own, so the observer reads the snapshot at each dispatch.
    fn observe_session(&self, agent_context: AgentContext) {
        if self.lifecycle.is_empty() {
            return;
        }
        let _task = spawn_session(
            self.bus.stream(),
            self.bus.lifecycle(),
            self.lifecycle.clone(),
            self.cwd.clone(),
            agent_context,
        );
    }

    /// The deadline one handler evaluation is bounded by: `[plugins].exec_timeout`,
    /// or the built-in default when the config sets none.
    pub(crate) fn handler_timeout(&self) -> Duration {
        Duration::from_millis(
            self.config
                .plugins
                .exec_timeout
                .unwrap_or(defaults::PLUGIN_EXEC_TIMEOUT_MS),
        )
    }

    /// Load one plugin `module` into its own engine and answer what it declares.
    ///
    /// `module` is the plugin's own directory: the declaration is read from its
    /// `mod.nu`. The error is the reason to skip this plugin; the caller logs it,
    /// so the host keeps loading the plugins discovered after it.
    async fn load_plugin(&mut self, module: &Path) -> Result<LoadedPlugin, String> {
        let engine = self.plugin_engine().map_err(|error| error.to_string())?;
        let declaration = declare(engine.clone(), module.join(MOD_SCRIPT)).await?;
        let manifest = declaration.manifest();
        self.register_tools(&engine, manifest.tools.as_slice())?;
        // The fact is the manifest's own summary, published once the catalog has
        // taken the tools: a plugin whose tool name the catalog refuses is a
        // skip, and a skip publishes the failure instead.
        self.retain_and_publish(FactRecord::PluginLoaded {
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            capabilities: manifest.capabilities.clone(),
            tools: manifest
                .tools
                .iter()
                .map(|tool| tool.name.clone())
                .collect(),
        });
        log::info!(
            "the plugin at `{}` loaded `{}` {}: {} tools, {} capabilities",
            module.display(),
            manifest.name,
            manifest.version,
            manifest.tools.len(),
            manifest.capabilities.len()
        );

        let plugin = manifest.name.clone();
        let mut loaded = LoadedPlugin {
            prompt: Vec::new(),
            lifecycle: Vec::new(),
        };
        for capability in &manifest.capabilities {
            if *capability == PluginCapability::OnPrompt {
                loaded.prompt.push(ScriptPromptHandler {
                    plugin: plugin.clone(),
                    engine: engine.clone(),
                });
            }
            if let Some(event) = LifecycleEvent::subscribed(*capability) {
                loaded.lifecycle.push((
                    event,
                    ScriptLifecycleHandler {
                        plugin: plugin.clone(),
                        engine: engine.clone(),
                        timeout: self.handler_timeout(),
                    },
                ));
            }
        }
        Ok(loaded)
    }

    /// An engine for one plugin: the host's command surface in the session's cwd,
    /// reading the session's interrupt flag and the session's resolved config.
    fn plugin_engine(&self) -> super::engine::Result<EmbeddedEngine> {
        EmbeddedEngine::new(
            self.cwd.clone(),
            Signals::new(Arc::clone(&self.interrupt)),
            HostServices::new(self.config.clone()),
        )
    }

    /// Register every tool `tools` declares on the session's tool server.
    ///
    /// The call is the one the closure tools use: a declared tool becomes a
    /// [`DynamicTool`] whose call evaluates the script's own command with the
    /// model's JSON arguments, so a plugin tool and a closure tool are gated,
    /// traced and truncated alike.
    ///
    /// Every name is checked before the first one registers, so a plugin whose
    /// catalog is partly unusable registers nothing.
    fn register_tools(&self, engine: &EmbeddedEngine, tools: &[PluginTool]) -> Result<(), String> {
        let named = tools
            .iter()
            .map(|tool| {
                ToolName::new(tool.name.as_str())
                    .map(|name| (name, tool))
                    .map_err(|error| error.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;

        for (name, tool) in named {
            let command = tool.name.clone();
            let call = engine.clone();
            let dynamic = DynamicTool::new(
                name,
                tool.description.clone(),
                tool.parameters.clone(),
                move |arguments| {
                    let call = call.clone();
                    let command = command.clone();
                    Box::pin(async move {
                        let value = call
                            .eval_tool(&command, arguments)
                            .await
                            .map_err(|error| ToolExecutionError::other(error.to_string()))?;
                        Ok(ToolOutput::text(value.to_string()))
                    })
                },
            );
            self.tool_server_handle.add_dynamic_tool(dynamic);
        }
        Ok(())
    }

    /// Interrupt every plugin evaluation when the session's cancel channel fires.
    ///
    /// The engine's [`Signals`] is the flag this method writes, which is what lets
    /// the host's managed `exec` Decl kill its process group while a plugin tool
    /// call is in flight.
    fn watch_cancel(&mut self) {
        let Some(mut cancel) = self.cancel.take() else {
            return;
        };
        let interrupt = Arc::clone(&self.interrupt);
        tokio::spawn(async move {
            while let Ok(event) = cancel.recv().await {
                if matches!(event, CancelEvent::Requested) {
                    interrupt.store(true, Ordering::Relaxed);
                }
            }
        });
    }
}

// endregion: --- PluginHost: Support

// region:    --- Support

/// The name the plugin directory `plugin` gives the plugin.
///
/// A skip is published before any declaration is read, so the directory is the
/// only identity the host holds: a plugin whose script does not parse has
/// declared no name of its own.
fn plugin_name(plugin: &Path) -> String {
    plugin.file_name().map_or_else(
        || plugin.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

// endregion: --- Support

// region:    --- DeclarationSource

/// The production declaration source: the embedded engine reads the script.
///
/// The engine is handed the script's own path, and reads it there: the parse keeps
/// the path, so a plugin's `use` of a sibling file resolves in the plugin's
/// directory rather than in the session's cwd.
///
/// The read and the evaluation are nushell's synchronous work, so [`Self::declare`]
/// is synchronous too: the host calls it on the blocking pool, never on a runtime
/// thread. A failure maps onto [`DeclarationError::Script`] — the script could not
/// be read or did not declare itself — so the declaration layer keeps its own
/// error family and the host has one failure to log.
impl DeclarationSource for EmbeddedEngine {
    fn declare(&self, script: &Path) -> Result<ScriptDeclarations, DeclarationError> {
        self.declarations(script)
            .map_err(|error| DeclarationError::Script {
                path: script.display().to_string(),
                message: error.to_string(),
            })
    }
}

/// Read `script`'s declaration on the blocking pool.
async fn declare(engine: EmbeddedEngine, script: PathBuf) -> Result<PluginDeclaration, String> {
    on_pool(move || PluginDeclaration::load(&engine, &script))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

// endregion: --- DeclarationSource

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/plugin/loader.rs"]
mod loader_test;

// endregion: --- Tests
