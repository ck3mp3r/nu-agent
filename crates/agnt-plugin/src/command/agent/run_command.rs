use std::sync::Arc;

use agnt_runtime::bus::{AgentEvent, AgentTx};
use agnt_runtime::config::StoreType;
use agnt_runtime::plugin::PLUGIN_DRAIN_TIMEOUT;
use nu_plugin::{EngineInterface, EvaluatedCall};
use nu_protocol::{LabeledError, Spanned, Value, engine::Closure};

use super::permissions::resolve_effective_permissions_config;
use super::tool_defs::ToolAssembly;
use super::{extract_tool_timeout, extract_tools_from_call, resolve_config, session_flags};

use crate::command::logging;
use crate::plugin::AgentPlugin;
use agnt_runtime::agent_context::AgentContext;
use agnt_runtime::conversation::{
    builder::{AgentRuntimeBuilder, McpAssembly, McpConnectError},
    runtime_build::{RuntimeBuildParams, build_runtime},
};
use agnt_runtime::session::resolver::{
    DefaultSessionResolver, SessionResolutionInput, SessionResolver,
};
use agnt_runtime::tools::closure::{ClosureEvaluator, ClosureMetadata, ClosureParameter};

use super::closure_support::{ResolvedClosure, json_to_nu_value};

/// Abstracts the engine inputs `run_inner` reads so its load → turn → shutdown
/// wiring can be driven without a live plugin context.
pub(crate) trait RunEngine {
    fn get_current_dir(&self) -> Result<String, LabeledError>;

    /// The parameters the closure `closure`'s source declares.
    fn resolve_closure_params(&self, closure: &Spanned<Closure>) -> Vec<ClosureParameter>;

    /// The evaluator the session's script tools run on, holding `tools`
    /// (name → closure) so a call by name reaches the closure it registered.
    fn closure_evaluator(&self, tools: Vec<(String, ResolvedClosure)>)
    -> Arc<dyn ClosureEvaluator>;
}

impl RunEngine for EngineInterface {
    fn get_current_dir(&self) -> Result<String, LabeledError> {
        self.get_current_dir()
            .map_err(|e| LabeledError::new(format!("Failed to resolve working directory: {e}")))
    }

    /// The parameters the closure `closure`'s source declares, or none when the
    /// engine cannot read that source.
    ///
    /// The lookup must run on the engine the plugin call handed in, never on a
    /// clone: a cloned engine carries a dead context, so its span lookup fails
    /// and every tool closure loses its parameters.
    fn resolve_closure_params(&self, closure: &Spanned<Closure>) -> Vec<ClosureParameter> {
        match self.get_span_contents(closure.span) {
            Ok(bytes) => {
                let source = String::from_utf8_lossy(&bytes).to_string();
                ClosureParameter::parse(&source)
            }
            Err(error) => {
                log::warn!(
                    "Failed to extract closure source for parameter resolution: {error}. \
                     Tool will have no parameters."
                );
                Vec::new()
            }
        }
    }

    fn closure_evaluator(
        &self,
        tools: Vec<(String, ResolvedClosure)>,
    ) -> Arc<dyn ClosureEvaluator> {
        Arc::new(super::closure_evaluator::NuClosureEvaluator::new(
            self.clone(),
            tools,
        ))
    }
}

/// Run the `agent` command in pipeline mode.
///
/// Pipeline mode consumes a piped prompt (string or record) and returns the
/// turn result as a Nushell `Value`. TUI, TTY, ACP, and A2A dispatch live in the
/// `agent` CLI; the plugin owns only the pipeline path.
pub(super) fn run_command(
    agent: &super::Agent,
    plugin: &AgentPlugin,
    engine: &EngineInterface,
    call: &EvaluatedCall,
    input: &Value,
) -> Result<Value, LabeledError> {
    // Initialize the process log: an explicit --log-level wins, otherwise
    // --verbose raises the level and --quiet lowers it.
    let level = match resolve_log_level_str(call)? {
        Some(level) => level.to_lowercase().parse::<log::LevelFilter>().map_err(|_| {
            LabeledError::new(format!(
                "Invalid log level '{level}'. Valid values: off, error, warn, info, debug, trace"
            ))
        })?,
        None => logging::environment_level(),
    };
    let name = call.get_flag::<String>("name").ok().flatten();
    logging::install_logging(name, level, call.head)?;

    let store_type = plugin.resolve_store_type(call)?;

    // Use the shared runtime from AgentPlugin — created once at plugin startup,
    // reused for all command invocations.
    let handle = plugin.runtime()?.handle().clone();
    let result = crate::block_on!(
        plugin,
        agent.run_inner(store_type, handle, engine, call, input)
    );
    // The command is over: append the ring to the log file so the lines a
    // failure cut short are still on disk.
    agnt_runtime::logging::LogStore::flush_process_ring();
    result
}

impl super::Agent {
    /// Run one pipeline invocation: load the session's plugins, run the turn, then
    /// shut the plugins down before the call returns.
    pub(crate) async fn run_inner<C: RunEngine>(
        &self,
        store_type: StoreType,
        handle: tokio::runtime::Handle,
        engine: &C,
        call: &EvaluatedCall,
        input: &Value,
    ) -> Result<Value, LabeledError> {
        let cwd = std::path::PathBuf::from(engine.get_current_dir()?);

        // Validate session flags
        let session_id = session_flags(call)?;

        // Resolve configuration from all sources with proper precedence:
        // 1. Resolve default role config (--model flag handled here)
        // Discovery comes first: the file the ladder selects carries the `[paths]`
        // values the full resolution below applies.
        let discovery = agnt_runtime::config::Paths::resolve_for_process(None).map_err(|e| {
            LabeledError::new(format!("Failed to resolve application paths: {e}"))
                .with_label(e.to_string(), call.head)
        })?;
        let (mut config, plugin_config) = resolve_config(call, &discovery.config_path)?;

        // The store path `[paths]` and `NU_AGENT_CACHE_HOME` resolve, passed on
        // verbatim: this site never joins the store file name.
        let paths = agnt_runtime::config::Paths::resolve_for_process(plugin_config.paths.as_ref())
            .map_err(|e| {
                LabeledError::new(format!("Failed to resolve application paths: {e}"))
                    .with_label(e.to_string(), call.head)
            })?;
        // `[paths].state_home` and `[paths].cache_home` only become known now: the
        // pre-load window logged to the derived default, and the grammar cache is
        // built from the resolved directory rather than read from the OS default.
        agnt_runtime::logging::LogStore::retarget_process(&paths.log_dir);
        let grammar_stores =
            Arc::new(agnt_runtime::tools::handler::tree_sitter::GrammarStores::from_paths(&paths));
        let rig = agnt_runtime::session::RigStoreConfig::new(store_type)
            .with_store_path(paths.store_path.clone());

        // Pipeline mode gets a bounded tool-turn budget unless explicitly configured.
        // User-specified value (via --max-turns or config file) always wins.
        if config.max_tool_turns.is_none() {
            config.max_tool_turns = Some(20);
        }

        // Extract tool timeout for ToolExecutor
        let tool_timeout = extract_tool_timeout(call);

        // Extract tools from --tools flag. A tool's neutral metadata reaches the
        // registry, which derives its definition; the closure handle stays with
        // the evaluator that holds the engine, registered under the same name.
        let tools_map = extract_tools_from_call(call)?;
        let mut closure_registry = agnt_runtime::tools::closure::ClosureRegistry::default();
        let mut resolved_tools = Vec::new();
        for (name, closure) in tools_map {
            let params = engine.resolve_closure_params(&closure);
            closure_registry.register(
                name.clone(),
                ClosureMetadata {
                    params: params.clone(),
                },
            );
            resolved_tools.push((name, ResolvedClosure { closure, params }));
        }
        let engine_arc: Arc<dyn ClosureEvaluator> = engine.closure_evaluator(resolved_tools);

        let agents_config = plugin_config.agents.clone();

        let mcp_config = agnt_runtime::tools::mcp::config::McpConfig::from_toml_config(
            &plugin_config,
        )
        .map_err(|err| LabeledError::new("Failed to load MCP config").with_label(err, call.head))?;

        // Load agent persona and resolve identity
        let (agent_name, cli_name) = super::args::extract_agent_flags(call);
        log::debug!("agent flags: agent_name={agent_name:?}, cli_name={cli_name:?}");

        let call_has_model_flag = call.get_flag::<Value>("model").ok().flatten().is_some();
        let persona_resolution = super::persona::resolve_persona(
            agent_name,
            &agents_config,
            &cwd,
            &paths.agents_dir,
            call,
            &mut config,
        )?;
        let persona = persona_resolution.persona;
        let agent_slug = persona_resolution.agent_slug;
        let agent_identity = persona_resolution.agent_identity;
        let agent_permissions_overlay = persona_resolution.agent_permissions_overlay;

        // The agent snapshot carries the persona slug; the runtime fills in the model
        // on construction and refreshes both cells on every switch.
        let agent_context = AgentContext::default().with_persona(agent_slug);

        // 3. Apply persona model (resolves heavy/light role, replaces config)
        super::runtime_build::apply_persona_model(
            &mut config,
            Some(&plugin_config),
            persona.as_ref().and_then(|p| p.model.as_deref()),
            call_has_model_flag,
        )
        .map_err(|error| crate::error::plugin_error(error, call.head))?;

        // 4. Apply persona config (front matter overrides)
        if let Some(p) = &persona {
            let cli_max_turns_provided =
                call.get_flag::<Value>("max-turns").ok().flatten().is_some();
            super::runtime_build::apply_persona_config(&mut config, p, cli_max_turns_provided);
        }

        // 5. Apply CLI flags LAST (highest priority)
        super::runtime_build::apply_cli_flags(&mut config, call);

        let (
            base_permissions,
            effective_permissions,
            cli_permissions_overlay,
            permissions_startup_summary,
        ) = resolve_effective_permissions_config(
            call,
            &plugin_config,
            agent_permissions_overlay.as_ref(),
            false,
        )?;

        // Signal bus shared by tool registration and the runtime.
        let bus = agnt_runtime::bus::Bus::default();

        // The shared assembly: one tool server every tool registers into, the
        // tool-result byte budget the config resolves to, and the MCP registry
        // path. This path connects its MCP servers before the session composes:
        // the piped turn starts at once, so a deferral would only move the wait
        // into it.
        let builder =
            AgentRuntimeBuilder::new(&config, cwd.clone(), paths.agents_dir.clone(), bus.clone());
        let mcp: McpAssembly = builder
            .connect_mcp(&mcp_config.mcp, plugin_config.vault.as_ref())
            .await
            .map_err(|e| match e {
                McpConnectError::Connect(msg) => {
                    LabeledError::new("Failed to connect MCP runtime").with_label(msg, call.head)
                }
                McpConnectError::Registry(msg) => {
                    LabeledError::new("Failed to build MCP tool registry")
                        .with_label(msg, call.head)
                }
            })?;

        let ToolAssembly {
            tool_definitions,
            baseline_tool_definitions,
            available_agents,
        } = builder
            .assemble(&mcp, &closure_registry, &agents_config, Vec::new())
            .map_err(|e| LabeledError::new("Invalid tool name").with_label(e, call.head))?;

        let resolver = DefaultSessionResolver::new(rig.clone());
        let session_resolution = resolver
            .resolve(SessionResolutionInput {
                // The plugin command is a single piped turn inside Nushell: it has
                // no terminal mode, so it keeps the session-less default and
                // persists only the session `--session` names.
                resolves_session: false,
                session_id,
                cwd: cwd.clone(),
            })
            .await
            .map_err(|error| crate::error::plugin_error(error, call.head))?;

        builder
            .build(
                &closure_registry,
                engine_arc.clone(),
                tool_timeout,
                paths.audit_log_path.clone(),
                Arc::clone(&grammar_stores),
            )
            .await
            .map_err(|error| crate::error::plugin_error(error, call.head))?;

        let mcp_caller_cwd = cwd.clone();

        // ── Preamble cache ────────────────────────────────────────────────────
        let (cached_agents_chain, cached_available_skills) = builder.preamble_cache();

        // ── Runtime construction ──────────────────────────────────────────────
        let mut runtime = build_runtime(RuntimeBuildParams {
            runtime: handle.clone(),
            config,
            plugin_config: Some(plugin_config.clone()),
            tool_definitions,
            baseline_tool_definitions,
            closure_registry,
            mcp_runtime: mcp.runtime,
            tool_server_handle: builder.tool_server_handle().clone(),
            tool_budget: builder.tool_budget(),
            mcp_lifecycle_projection: mcp.lifecycle_projection,
            mcp_server_configs: mcp_config.mcp.clone(),
            mcp_caller_cwd: Some(mcp_caller_cwd),
            vault: plugin_config.vault.clone(),
            mcp_registry: mcp.registry,
            engine: engine_arc.clone(),
            rig,
            final_session_id: session_resolution.final_session_id,
            base_permissions,
            effective_permissions,
            cli_permissions_overlay,
            permissions_startup_summary,
            persona_body: persona.as_ref().map(|p| p.body.clone()),
            agent_identity,
            agent_description: persona.as_ref().and_then(|p| p.description.clone()),
            agent_icon: persona.as_ref().and_then(|p| p.icon.clone()),
            cached_agents_chain,
            cached_available_skills,
            available_agents,
            agents_config,
            cwd: cwd.clone(),
            paths,
            bus: bus.clone(),
            agent_context,
            compactor_model: None,
        })
        .await
        .map_err(|error| crate::error::plugin_error(error, call.head))?;

        // Install the session's plugins before the turn. The load registers their
        // tools and the runtime reads the catalog the turn dispatches on after it,
        // so a discovered plugin's tool is dispatchable from the piped prompt. The
        // load is fail-open: a plugin that cannot load is logged and skipped.
        runtime.load_plugins().await;

        // Agent-class notifications ride a process-wide channel no session bus
        // carries, so the plugins subscribe to it here, as the acp session does
        // when it opens. The invocation is this path's one lifetime: the channel
        // is created with it and closed when it ends.
        let agent_tx = AgentTx::new("agent", 16);
        let agent_observer = runtime.observe_agent_events(&agent_tx);

        // The invocation has started. The publish sits before the fallible input
        // extraction below, so every exit path after the subscribe pairs it with
        // the stop below: an invocation that announced itself always announces
        // its end.
        let _ = agent_tx
            .send(AgentEvent::Started {
                mode: "pipeline".to_string(),
            })
            .await;

        log::debug!(
            "runtime: agent_persona_body_len={:?}, agent_identity={:?}, agent_description={:?}",
            runtime.persona_body_len(),
            runtime.agent_identity(),
            runtime.agent_description()
        );

        // ── Pipeline turn ──────────────────────────────────────────────────────
        // Extraction is inside the bracket: a malformed input fails here, after
        // the observers subscribed, so its error still leaves through the stop
        // publish and the drain below.
        let turn = match super::input::extract_prompt_and_context(input) {
            Ok((prompt, context)) => {
                agnt_runtime::orchestrator::run_single_turn(
                    &mut runtime,
                    // The one-shot pipeline runs the user's own prompt: it belongs to
                    // no external task, so the turn is unattributed.
                    None,
                    prompt,
                    context,
                )
                .await
                .map_err(|error| crate::error::plugin_error(error, call.head))
                .and_then(|result| {
                    json_to_nu_value(&result, call.head).map_err(|error| {
                        LabeledError::new(format!("Failed to convert the turn result: {error}"))
                    })
                })
            }
            Err(err) => Err(err),
        };

        // The invocation is over. The session's own beats land first: its
        // observer is asked to deliver what is queued and end, bounded by the
        // drain deadline, so a resolution or turn-completed beat is never
        // abandoned behind the release below. Then the process-wide stop is
        // published, so every stop handler is queued against an observer that is
        // already subscribed (`serve` publishes in this order), and the
        // observer's close is what ends its drain: a handler that outlasts the
        // shared deadline is abandoned, never awaited open-ended. A turn that
        // failed keeps its own error and stops with the failure reason.
        runtime.shutdown_plugins().await;
        let reason = if turn.is_ok() { "shutdown" } else { "error" };
        let _ = agent_tx
            .send(AgentEvent::Shutdown {
                reason: reason.to_string(),
            })
            .await;
        drop(agent_tx);
        if let Some(observer) = agent_observer
            && tokio::time::timeout(PLUGIN_DRAIN_TIMEOUT, observer)
                .await
                .is_err()
        {
            log::warn!("the plugin stop handlers did not drain within {PLUGIN_DRAIN_TIMEOUT:?}");
        }
        turn
    }
}

// region:    --- Support

/// Resolve the log level string from `--log-level`, `--verbose`, and `--quiet`.
///
/// An explicit `--log-level` always wins. Otherwise `--quiet` selects `error`
/// and `--verbose` selects `debug`. With none of the flags set, `None` leaves
/// the level to `RUST_LOG` and its `info` default.
fn resolve_log_level_str(call: &EvaluatedCall) -> Result<Option<String>, LabeledError> {
    if let Some(level) = call.get_flag::<String>("log-level")? {
        return Ok(Some(level));
    }
    if call.has_flag("quiet")? {
        return Ok(Some("error".to_string()));
    }
    if call.has_flag("verbose")? {
        return Ok(Some("debug".to_string()));
    }
    Ok(None)
}

// endregion: --- Support
