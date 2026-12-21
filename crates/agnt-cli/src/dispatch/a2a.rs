//! A2A agent server dispatch for the CLI.
//!
//! Runs the full default-mode runtime (config, persona, permissions, tools,
//! MCP, session) with an A2A server in the background. Incoming A2A tasks are
//! injected as prompts into the interactive loop, and A2A tools are registered
//! on the tool server so the agent can talk to peers.

use std::io::IsTerminal;
use std::sync::Arc;

use agnt_a2a::{AgentBuilder, Skill};
use agnt_runtime::agent_context::AgentContext;
use agnt_runtime::config::defaults;
use agnt_runtime::conversation::builder::{
    AgentRuntimeBuilder, BuildInput, ToolAssembly, assemble_tool_definitions,
};
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::conversation::runtime_build::{
    RuntimeBuildParams, apply_persona_config, apply_persona_model, build_preamble_cache,
    build_runtime,
};
use agnt_runtime::plugin::{DisplayContext, EmbeddedEngine, HostServices};
use agnt_runtime::session::resolver::{
    DefaultSessionResolver, SessionResolutionInput, SessionResolver,
};
use agnt_runtime::tools::closure::{ClosureEvaluator, ClosureRegistry};
use agnt_runtime::tools::handler::McpToolRegistry;
use agnt_runtime::tools::mcp::config::McpConfig;
use agnt_runtime::types::{ToolAnnotations, ToolDefinition, ToolName, ToolServer};
use agnt_runtime::utils::process_env;
use nu_protocol::{Signals, Span};

use crate::A2aArgs;
use crate::AgentArgs;
use crate::error::{Error, Result};
use crate::mode::{A2aContext, TuiHydrationInput, TuiModeOptions, run_log_mode, run_tui_mode};
#[cfg(feature = "tty")]
use crate::mode::{TerminalLoop, TtyModeOptions, run_tty_loop_mode};

use super::config::init_highlight_languages;
use super::mode_policy::ModePolicy;
use super::permissions::resolve_effective_permissions_from_clap;
use super::persona::resolve_peer_persona_from_clap;

// region:    --- Functions

/// Start the A2A agent server and run the selected mode's body over it.
///
/// The subcommand takes no prompt: TUI draws the screen, TTY hosts the prompt
/// loop, and headless stands on the same lanes as a promptless log. The server
/// shuts down after the body ends.
pub async fn run_a2a(args: &AgentArgs, a2a: &A2aArgs) -> Result<()> {
    // Discovery comes first: the file the ladder selects carries both the `mode`
    // key the surface selection reads and the `[paths]` values the full
    // resolution below applies.
    let discovery = agnt_runtime::config::Paths::resolve_for_process(None)
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    let mode = args.resolve_mode(&process_env(), &discovery.config_path)?;
    mode.ensure_a2a_entry_served()?;
    args.ensure_log_format_served(mode)?;
    // The TTY arm hosts the prompt loop and takes no prompt to fall back to, so a
    // run with no terminal to read keys from has nothing to host.
    mode.ensure_surface_served(std::io::stdin().is_terminal())?;
    let cwd = std::env::current_dir()
        .map_err(|e| Error::Custom(format!("Failed to resolve working directory: {e}")))?;
    let ui_policy = args.ui_policy(mode);

    let session_id = args.session.clone();

    let (mut config, plugin_config) = args.resolve_config(&discovery.config_path, true)?;

    // The renderer resolves every language hint against one syntax set; install
    // the configured one before the first transcript is drawn.
    init_highlight_languages(&plugin_config);

    let store_type = args.store_type(config.session_store_type)?;
    let paths = agnt_runtime::config::Paths::resolve_for_process(plugin_config.paths.as_ref())
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    // `[paths].state_home` and `[paths].cache_home` only become known now: the
    // pre-load window logged to the derived default, and the grammar cache is
    // built from the resolved directory rather than read from the OS default.
    agnt_runtime::logging::LogStore::retarget_process(&paths.log_dir);
    let grammar_stores =
        Arc::new(agnt_runtime::tools::handler::tree_sitter::GrammarStores::from_paths(&paths));
    let theme_path = paths.theme_path.clone();
    let rig = agnt_runtime::session::RigStoreConfig::new(store_type)
        .with_store_path(paths.store_path.clone());

    // Apply mode-specific defaults for max_tool_turns if not explicitly configured.
    // User-specified value (via --max-turns or config file) always wins.
    if config.max_tool_turns.is_none() && !mode.is_tui() {
        config.max_tool_turns = Some(20);
    }

    let tool_timeout = args.tool_timeout()?;

    // The CLI has no closure tools.
    let closure_registry = ClosureRegistry::default();

    let agents_config = plugin_config.agents.clone();

    let mcp_config = McpConfig::from_toml_config(&plugin_config)
        .map_err(|e| Error::Custom(format!("Failed to load MCP config: {e}")))?;

    let (agent_name, cli_name) = (args.agent.clone(), args.name.clone());
    let has_explicit_name = cli_name.is_some();

    let cli_model_provided = args.model.is_some();
    let persona_resolution = resolve_peer_persona_from_clap(
        agent_name,
        cli_name,
        &agents_config,
        &cwd,
        &paths.agents_dir,
    )?;
    let persona = persona_resolution.persona;
    let agent_slug = persona_resolution.agent_slug;
    let agent_identity = persona_resolution.agent_identity;
    let messaging_identity = persona_resolution.messaging_identity;
    let agent_permissions_overlay = persona_resolution.agent_permissions_overlay;

    // The agent snapshot carries the persona slug; the runtime fills in the model
    // on construction and refreshes both cells on every switch.
    let agent_context = AgentContext::default().with_persona(agent_slug);

    apply_persona_model(
        &mut config,
        Some(&plugin_config),
        persona.as_ref().and_then(|p| p.model.as_deref()),
        cli_model_provided,
    )?;

    if let Some(p) = &persona {
        apply_persona_config(&mut config, p, args.max_turns.is_some());
    }

    args.apply_overrides(&mut config);

    let (
        base_permissions,
        effective_permissions,
        cli_permissions_overlay,
        permissions_startup_summary,
    ) = resolve_effective_permissions_from_clap(
        &plugin_config,
        agent_permissions_overlay.as_ref(),
        mode,
    );

    // ── A2A agent startup ─────────────────────────────────────────────────
    let a2a_agent_name = messaging_identity.as_deref().unwrap_or("agent");
    let mesh_key = agnt_a2a::mesh_key::resolve_mesh_key(a2a.mesh_key.clone(), &cwd);

    // The composition root owns the transport: one client, built here, threaded
    // into every A2A call and push delivery. `A2aClient` stamps the protocol
    // headers on each request, so the transport carries no per-call policy. The
    // process-wide TLS provider is installed once in `main`, before any
    // dispatch reaches this point.
    let transport = reqwest::Client::builder()
        .build()
        .map_err(|e| Error::Custom(format!("A2A transport: {e}")))?;

    let mut builder = AgentBuilder::new(a2a_agent_name).has_explicit_name(has_explicit_name);
    if let Some(desc) = persona.as_ref().and_then(|p| p.description.as_deref()) {
        builder = builder.description(desc);
    }
    // Populate A2A skills from the agent persona so other agents can see what
    // this agent does via agent.getCard / agent.list.
    if let Some(persona) = &persona {
        let persona_skill = Skill {
            id: persona.name.clone().unwrap_or_default(),
            name: persona.name.clone().unwrap_or_default(),
            description: persona.description.clone().unwrap_or_default(),
            inputs: None,
            outputs: None,
        };
        builder = builder.skills(vec![persona_skill]);
    }

    let mut a2a_handle = match builder
        .port(a2a.port)
        .mesh_key(mesh_key)
        .with_transport(transport)
        .build()
        .await
    {
        Ok(handle) => handle,
        Err((err, Some(server))) => {
            server.shutdown().await;
            return Err(Error::Custom(format!("A2A startup failed: {err}")));
        }
        Err((err, None)) => return Err(Error::Custom(format!("A2A startup failed: {err}"))),
    };

    log::info!(
        "A2A agent '{a2a_agent_name}' listening on {}",
        a2a_handle.server.local_url
    );

    // The teams spawn flow cannot read this log, so the same address is
    // published to the file it polls. A failed publish costs the flow its
    // readiness signal, never the agent its server.
    let published = super::agent_url_file::AgentUrlFile::resolve_for_process(a2a_agent_name)
        .and_then(|file| file.publish(&a2a_handle.server.local_url));
    if let Err(err) = published {
        log::warn!("{err}");
    }

    // Create the tool server handle ONCE — both builtins and MCP servers register into it.
    let tool_server_handle = ToolServer::new().run();

    let mcp_runtime = if mcp_config.mcp.is_empty() {
        None
    } else {
        Some(
            agnt_runtime::tools::mcp::runtime::connect_servers(
                &tool_server_handle,
                &mcp_config.mcp,
                Some(cwd.as_path()),
                config
                    .max_tool_result_bytes
                    .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES),
                plugin_config.vault.as_ref(),
                agnt_runtime::tools::mcp::runtime::CONNECT_DEADLINE,
            )
            .await
            .map_err(|msg| Error::Custom(format!("Failed to connect MCP runtime: {msg}")))?,
        )
    };

    let discovered_mcp_tools = mcp_runtime
        .as_ref()
        .map(|runtime| runtime.discovered_tools().to_vec())
        .unwrap_or_default();

    let mcp_lifecycle_projection = mcp_runtime
        .as_ref()
        .map(|runtime| runtime.lifecycle_projection(&mcp_config.mcp))
        .unwrap_or_default();

    let mcp_registry = McpToolRegistry::from_tools(discovered_mcp_tools.clone())
        .map_err(|msg| Error::Custom(format!("Failed to build MCP tool registry: {msg}")))?;

    // The a2a subcommand always runs the server, so the A2A tool definitions
    // are registered for the LLM.
    let peer_definitions = peer_tool_definitions(true)
        .map_err(|e| Error::Custom(format!("Invalid tool name: {e}")))?;

    let ToolAssembly {
        tool_definitions,
        baseline_tool_definitions,
        available_agents,
    } = assemble_tool_definitions(
        &closure_registry,
        &agents_config,
        &discovered_mcp_tools,
        &cwd,
        &paths.agents_dir,
        peer_definitions,
    )
    .map_err(|e| Error::Custom(format!("Invalid tool name: {e}")))?;

    let resolver = DefaultSessionResolver::new(rig.clone());
    let mut session_resolution = resolver
        .resolve(SessionResolutionInput {
            resolves_session: mode.resolves_session(),
            session_id,
            cwd: cwd.clone(),
        })
        .await
        .map_err(Error::from)?;

    // Signal bus shared by tool registration and the runtime.
    let bus = agnt_runtime::bus::Bus::default();

    // The session's own Nushell: plugin scripts run in it, in-process. The CLI
    // owns the engine, so nothing here reaches `nu_plugin_agent`. Its display
    // context stays empty: the plugin engines the runtime's host builds carry the
    // session's own, which the surface keeps current.
    let engine: Arc<dyn ClosureEvaluator> = Arc::new(
        EmbeddedEngine::new(
            cwd.clone(),
            Signals::empty(),
            HostServices::new(
                plugin_config.clone(),
                DisplayContext::default(),
                paths.agents_dir.clone(),
            ),
        )
        .map_err(|e| Error::Custom(format!("Failed to build the plugin engine: {e}")))?,
    );

    let () = AgentRuntimeBuilder::new(BuildInput {
        tool_server_handle: &tool_server_handle,
        closure_registry: &closure_registry,
        cwd: cwd.clone(),
        engine: Arc::clone(&engine),
        span: Span::unknown(),
        tool_timeout,
        session: session_resolution.session.as_mut(),
        max_tool_result_bytes: config
            .max_tool_result_bytes
            .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES),
        bus: bus.clone(),
        audit_log_path: paths.audit_log_path.clone(),
        grammar_stores: Arc::clone(&grammar_stores),
    })
    .build()
    .await
    .map_err(Error::from)?;

    // ── A2A tool registration ─────────────────────────────────────────────
    // Must run BEFORE build_runtime() so tools are available when the agent
    // context snapshots its tool set.
    let a2a_tool_ctx = a2a_handle.a2a_tool_context(tokio::runtime::Handle::current());
    if let Err(e) = agnt_a2a::register_tools_on_server(&tool_server_handle, a2a_tool_ctx).await {
        log::warn!("A2A tool registration failed (non-fatal): {e}");
    }

    let (cached_agents_chain, cached_available_skills) =
        build_preamble_cache(&cwd, &paths.agents_dir);

    let mut runtime = build_runtime(RuntimeBuildParams {
        runtime: tokio::runtime::Handle::current(),
        config,
        plugin_config: Some(plugin_config.clone()),
        tool_definitions,
        baseline_tool_definitions,
        closure_registry,
        mcp_runtime,
        tool_server_handle,
        mcp_lifecycle_projection,
        mcp_server_configs: mcp_config.mcp.clone(),
        mcp_caller_cwd: Some(cwd.clone()),
        vault: plugin_config.vault.clone(),
        mcp_registry,
        engine,
        rig,
        final_session_id: session_resolution.final_session_id.clone(),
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
    .map_err(Error::from)?;

    // Install the session's plugins before the first turn. The load registers their
    // tools and the runtime reads the catalog the turn dispatches on after it, so a
    // discovered plugin's tool is dispatchable from the first peer task. The load is
    // fail-open: a plugin that cannot load is logged and skipped.
    runtime.load_plugins().await;

    // ── Extract A2A receivers into the mode context ──────────────────────
    // The mode functions consume the bridged channels to inject incoming A2A
    // tasks as prompts and to auto-complete them. The raw channels stay here:
    // the bridge below is their single consumer, and it converts each transport
    // event to the runtime's external-task vocabulary once, for both modes.
    let mut a2a_context = A2aContext {
        task_rx: a2a_handle.server.take_incoming_task_receiver(),
        completion_rx: a2a_handle.take_completion_receiver(),
        task_cancel_rx: a2a_handle.take_task_cancel_receiver(),
        task_store: Some(a2a_handle.task_store()),
        card_handle: a2a_handle.card_handle(),
        cache: Some(a2a_handle.cache()),
        self_port: Some(a2a_handle.server.port),
        discovery: Some(a2a_handle.discovery_handle()),
        mesh_key: Some(a2a_handle.mesh_key().to_string()),
        ..Default::default()
    };
    // Convert the transport events to the runtime's external-task vocabulary
    // once, here, so both modes consume only runtime types. Each forwarder is
    // the single consumer of its raw channel.
    a2a_context.bridge_a2a_channels();

    // The harness is complete: the runtime is built, the plugins are loaded and
    // the peer channels are bridged, so a peer task can be served. The readiness
    // probe answers 200 from here on, at the same seam the headless banner draws.
    a2a_handle.server.mark_ready();

    let result = match mode {
        AgentMode::Tui => {
            let theme_name = a2a.ui.theme_name(&plugin_config, &theme_path)?;
            run_tui_mode(
                runtime,
                None,
                None,
                ui_policy,
                TuiHydrationInput {
                    should_hydrate: session_resolution.should_hydrate_transcript,
                    initial_records: session_resolution.initial_records,
                },
                TuiModeOptions {
                    a2a: a2a_context,
                    theme_name,
                    mcp_connect: None,
                },
            )
            .await
            .map(|_| ())
        }
        AgentMode::Headless => {
            // A container runs no prompt and has no terminal: the A2A
            // subcommand is a standing log of what peers ask this agent, painted
            // with the same renderer the interactive mode uses. `use_color`
            // gates the renderer only; it selects nothing.
            let use_color = std::io::stderr().is_terminal();
            let surface = args.log_surface(mode, use_color);
            let theme_name = a2a.ui.theme_name(&plugin_config, &theme_path)?;
            let theme = agnt_render::Theme::from(&theme_name.resolve());
            let boot = crate::mode::BootComplete {
                agent: a2a_agent_name.to_string(),
                local_url: a2a_handle.server.local_url.clone(),
            };
            run_log_mode(&mut runtime, ui_policy, surface, theme, boot, a2a_context)
                .await
                .map(|_| ())
        }
        #[cfg(feature = "tty")]
        AgentMode::Tty => {
            // No prompt to serve, so the loop is the body: it hosts the session the
            // server's lanes feed. The URL the server bound is non-visual readiness —
            // the process log, `/ready`, and the spawn flow's file — so no row of it
            // paints above the composer. A loop session carries no history hydration.
            let stderr_is_tty = std::io::stderr().is_terminal();
            let theme_name = a2a.ui.theme_name(&plugin_config, &theme_path)?;
            let options = TtyModeOptions {
                ui_policy,
                is_terminal: stderr_is_tty,
                theme_name,
            };
            run_tty_loop_mode(
                &mut runtime,
                options,
                a2a_context,
                std::io::stderr(),
                TerminalLoop,
            )
            .await
            .map(|_| ())
        }
        #[cfg(not(feature = "tty"))]
        AgentMode::Tty => mode.ensure_a2a_entry_served(),
    };

    // Shut down the A2A agent after the interactive loop ends.
    log::info!("Shutting down A2A agent...");
    a2a_handle.shutdown().await;

    result
}

// endregion: --- Functions

// region:    --- Support

/// Map the A2A peer tool registry into rig tool definitions.
///
/// Returns an empty vec when `enabled` is false. A tool name the rig type
/// rejects surfaces as text so the caller can wrap it in its own error type.
pub(crate) fn peer_tool_definitions(
    enabled: bool,
) -> core::result::Result<Vec<ToolDefinition>, String> {
    if !enabled {
        return Ok(Vec::new());
    }
    agnt_a2a::a2a_tool_defs()
        .into_iter()
        .map(|def| {
            Ok(ToolDefinition {
                annotations: ToolAnnotations::default(),
                name: ToolName::new(def.name).map_err(|e| e.to_string())?,
                description: def.description,
                parameters: def.parameters,
            })
        })
        .collect()
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/a2a.rs"]
mod a2a_test;

// endregion: --- Tests
