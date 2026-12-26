//! Loading one plugin: its own engine, the tools it declares, the filters and
//! handlers those capabilities become, and the record the load publishes.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use agnt_kernel::ErrorRecord;
use agnt_kernel::plugin::{PluginCapability, PluginCommand, PluginCommandSummary, PluginTool};
use rig::tool::{DynamicTool, ToolExecutionError, ToolOutput};

use crate::bus::{CancelEvent, FactRecord};
use crate::config::defaults;
use crate::protocol::slash::SLASH_COMMAND_ORDER;
use crate::tools::handler::ExecutionErrorFromKind;
use crate::types::ToolName;

use super::super::PluginEngine;
use super::super::discovery::MOD_SCRIPT;
use super::super::engine::{EngineError, EvalClass};
use super::super::events::{LifecycleEvent, ScriptLifecycleHandler};
use super::super::host::HostServices;
use super::super::on_prompt::ScriptPromptHandler;
use super::source::declare;
use super::{LoadedPlugin, PluginHost};

// region:    --- PluginHost: Support

impl PluginHost {
    /// Retain one plugin's outcome on the load summary, then publish the same
    /// record on the session's facts concern.
    ///
    /// One record is built and both readers see it, so a surface that seeds from
    /// the summary and one that folds the ring cannot disagree.
    pub(super) fn retain_and_publish(&mut self, fact: FactRecord) {
        self.summary.push(fact.clone());
        let _ = self.facts.publish(fact);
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
    /// `module` is the plugin's own directory: the declaration is read from the
    /// backend's entry script at that directory's root (`mod.nu` under the Nushell
    /// backend, `init.lua` under the Lua backend). The error is the reason to skip
    /// this plugin; the caller logs it, so the host keeps loading the plugins
    /// discovered after it.
    pub(super) async fn load_plugin(&mut self, module: &Path) -> Result<LoadedPlugin, String> {
        let engine = self.plugin_engine().map_err(|error| error.to_string())?;
        let declaration = declare(engine.clone(), module.join(MOD_SCRIPT)).await?;
        let manifest = declaration.manifest();
        self.register_tools(&engine, manifest.tools.as_slice())?;
        let commands = self.register_commands(manifest.commands.as_slice())?;
        // The cards the plugin's tools declare are recorded last, once its tools
        // and its commands are both accepted: a plugin the host skips contributes
        // no card, so a gated call never asks an engine the load abandoned.
        let timeout = self.handler_timeout();
        self.previews =
            self.previews
                .clone()
                .append_tools(manifest.tools.as_slice(), &engine, timeout);
        // The fact is the manifest's own summary, published once the catalog has
        // taken the tools and the registry has taken the commands: a plugin whose
        // tool name the catalog refuses, or whose command name the registry
        // refuses, is a skip, and a skip publishes the failure instead.
        self.retain_and_publish(FactRecord::PluginLoaded {
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            capabilities: manifest.capabilities.clone(),
            tools: manifest
                .tools
                .iter()
                .map(|tool| tool.name.clone())
                .collect(),
            commands: commands
                .iter()
                .map(|command| PluginCommandSummary {
                    name: command.name.clone(),
                    description: command.description.clone(),
                })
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
            commands,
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
    /// reading the turn's interrupt gate and the session's resolved config.
    ///
    /// One engine per plugin, and one parse of its script: the eval classes a
    /// session runs — tools, lifecycle beats, prompt filters — differ in the
    /// signals injected at each eval, not in the engine they evaluate on.
    pub(super) fn plugin_engine(&self) -> super::super::engine::Result<PluginEngine> {
        PluginEngine::new_gated(
            self.cwd.clone(),
            HostServices::new(
                self.config.clone(),
                self.display.clone(),
                self.agents_dir.clone(),
            ),
            self.tool_gate.clone(),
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
    fn register_tools(&self, engine: &PluginEngine, tools: &[PluginTool]) -> Result<(), String> {
        let named = tools
            .iter()
            .map(|tool| {
                ToolName::new(tool.name.as_str())
                    .map(|name| (name, tool))
                    .map_err(|error| error.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;

        for (name, tool) in named {
            let dynamic = dynamic_tool(name, tool, engine);
            self.tool_server_handle.add_dynamic_tool(dynamic);
        }
        Ok(())
    }

    /// Check every command `commands` declares, and answer the ones the session
    /// registers.
    ///
    /// A command's name is the label the surface renders with a `/`, so it may not
    /// repeat a host slash label and may not repeat a name an earlier plugin
    /// registered. Every name is checked before the first one registers, so a plugin
    /// whose commands are partly unusable registers none of them.
    fn register_commands(&self, commands: &[PluginCommand]) -> Result<Vec<PluginCommand>, String> {
        for command in commands {
            if let Some(label) = host_label(&command.name) {
                return Err(format!(
                    "the command `{}` collides with the host slash command `{label}`",
                    command.name
                ));
            }
            if self.commands.contains_key(&command.name) {
                return Err(format!(
                    "the command `{}` is already registered by a plugin loaded earlier this session",
                    command.name
                ));
            }
        }
        Ok(commands.to_vec())
    }

    /// The turn's interrupt guard: its drop asks the gate to stand the turn's
    /// interrupt down — clearing the flag now when the turn's own calls are done,
    /// or leaving the clear to the last of them.
    pub(crate) fn tools_interrupt_guard(&self) -> super::ToolsInterruptGuard {
        super::ToolsInterruptGuard::new(self.tool_gate.clone())
    }

    /// Interrupt every plugin tool evaluation when the session's cancel channel fires.
    ///
    /// The engine's [`Signals`] is the flag this method writes, which is what lets
    /// the host's managed `exec` Decl kill its process group while a plugin tool
    /// call is in flight.
    pub(super) fn watch_cancel(&mut self) {
        let Some(mut cancel) = self.cancel.take() else {
            return;
        };
        let interrupt = self.tool_gate.interrupt();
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

/// The dynamic tool one declared `tool` becomes.
///
/// The call is the one the closure tools use: it evaluates the plugin's own
/// command with the model's JSON arguments, and a failure maps through the
/// engine error's own record, so the classification reaches the kernel channel
/// instead of arriving as a flat sentence.
pub(super) fn dynamic_tool(
    name: ToolName,
    tool: &PluginTool,
    engine: &PluginEngine,
) -> DynamicTool {
    let command = tool.name.clone();
    let call = engine.clone();
    DynamicTool::new(
        name,
        tool.description.clone(),
        tool.parameters.clone(),
        move |arguments| {
            let call = call.clone();
            let command = command.clone();
            Box::pin(async move {
                let value = call
                    .eval_command(&command, arguments, EvalClass::Tool)
                    .await
                    .map_err(|error| execution_error(&error))?;
                Ok(ToolOutput::text(value.to_string()))
            })
        },
    )
}

/// The rig error a plugin tool call fails with.
///
/// The engine error states the record; the frozen kernel→rig table states the
/// routing, so this mapping changes no routing: a plugin `NotFound` still rides
/// rig `Other`, exactly as the table produced it before the record existed.
pub(super) fn execution_error(error: &EngineError) -> ToolExecutionError {
    let record = ErrorRecord::from(error);
    ToolExecutionError::for_kind(record.kind, record.message)
}

/// The name the plugin directory `plugin` gives the plugin.
///
/// A skip is published before any declaration is read, so the directory is the
/// only identity the host holds: a plugin whose script does not parse has
/// declared no name of its own. The runtime reads the same name for the plugins
/// a load has not resolved yet.
pub(crate) fn plugin_name(plugin: &Path) -> String {
    plugin.file_name().map_or_else(
        || plugin.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The host slash label `name` collides with, when it names one.
///
/// [`SlashCommand::label`] is the reserved-name authority and carries the leading
/// `/`; a declared command's name carries none, so the two are compared after it
/// is trimmed.
fn host_label(name: &str) -> Option<&'static str> {
    SLASH_COMMAND_ORDER
        .into_iter()
        .map(|command| command.label())
        .find(|label| label.trim_start_matches('/') == name)
}

// endregion: --- Support
