//! Agent runtime construction and mode dispatch for the CLI.

use std::io::IsTerminal;
use std::sync::Arc;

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
use agnt_runtime::types::ToolServer;
use nu_protocol::{Signals, Span};

use crate::AgentArgs;
use crate::UiArgs;
use crate::error::{Error, Result};
use crate::mode::{
    A2aContext, TtyModeOptions, TuiHydrationInput, TuiModeOptions, run_tty_mode, run_tui_mode,
};

use super::config::{
    apply_cli_flags_from_clap, extract_tool_timeout_from_clap, init_highlight_languages,
    resolve_config_from_clap, resolve_store_type_from_clap, resolve_theme_from_clap,
    resolve_ui_policy_from_clap,
};
use super::permissions::resolve_effective_permissions_from_clap;
use super::persona::resolve_persona_from_clap;

// region:    --- Functions

/// Build the runtime from clap args and dispatch to the selected mode.
///
/// `prompt` is `Some` for a single turn (positional arg or piped stdin) and
/// `None` when no prompt was handed in. The mode is the one `--mode` named; no
/// part of this path infers it from the terminal state.
///
/// A mode this entry point does not serve is refused here, before the build: no
/// startup runs for a run that cannot use it.
pub async fn run_agent(args: &AgentArgs, prompt: Option<String>, ui: &UiArgs) -> Result<()> {
    let mode = args.mode;
    ensure_local_mode_served(mode)?;
    ensure_log_format_served(args)?;
    let cwd = std::env::current_dir()
        .map_err(|e| Error::Custom(format!("Failed to resolve working directory: {e}")))?;
    let ui_policy = resolve_ui_policy_from_clap(args, mode);

    let session_id = args.session.clone();

    // Discovery comes first: the file the ladder selects carries the `[paths]`
    // values the full resolution below applies.
    let discovery = agnt_runtime::config::Paths::resolve_for_process(None)
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    let (mut config, plugin_config) =
        resolve_config_from_clap(args, &discovery.config_path, false)?;

    // The renderer resolves every language hint against one syntax set; install
    // the configured one before the first transcript is drawn.
    init_highlight_languages(&plugin_config);

    let store_type = resolve_store_type_from_clap(args, config.session_store_type)?;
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

    let tool_timeout = extract_tool_timeout_from_clap(args)?;

    // The CLI has no closure tools.
    let closure_registry = ClosureRegistry::default();

    let agents_config = plugin_config.agents.clone();

    let mcp_config = McpConfig::from_toml_config(&plugin_config)
        .map_err(|e| Error::Custom(format!("Failed to load MCP config: {e}")))?;

    let (agent_name, cli_name) = (args.agent.clone(), args.name.clone());

    let cli_model_provided = args.model.is_some();
    let persona_resolution = resolve_persona_from_clap(
        agent_name,
        cli_name,
        &agents_config,
        &cwd,
        &paths.agents_dir,
    )?;
    let persona = persona_resolution.persona;
    let agent_slug = persona_resolution.agent_slug;
    let agent_identity = persona_resolution.agent_identity;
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

    apply_cli_flags_from_clap(&mut config, args);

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

    // The default mode never starts an A2A server, so no peer tools are registered.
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
        Vec::new(),
    )
    .map_err(|e| Error::Custom(format!("Invalid tool name: {e}")))?;

    let resolver = DefaultSessionResolver::new(rig.clone());
    let mut session_resolution = resolver
        .resolve(SessionResolutionInput {
            use_tui: mode.is_tui(),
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
    // discovered plugin's tool is dispatchable from the first prompt. The load is
    // fail-open: a plugin that cannot load is logged and skipped.
    runtime.load_plugins().await;

    match mode {
        AgentMode::Tui => {
            let theme_name =
                resolve_theme_from_clap(ui.theme.as_deref(), &plugin_config, &theme_path)?;
            run_tui_mode(
                runtime,
                prompt,
                None,
                ui_policy,
                TuiHydrationInput {
                    should_hydrate: session_resolution.should_hydrate_transcript,
                    initial_messages: session_resolution.initial_messages,
                    last_total_tokens: session_resolution.last_total_tokens,
                },
                TuiModeOptions {
                    a2a: A2aContext::default(),
                    theme_name,
                },
            )
            .await
            .map(|_| ())
        }
        AgentMode::Tty => {
            // TTY mode is the transcript as text: the TUI's message blocks, tool
            // cards, reasoning rail and spacing, painted on stderr. A run without
            // a terminal (a pipe, a redirect) degrades to the same frame with no
            // colour and no live row rather than failing: the prompt is the one
            // the caller already handed in.
            let stderr_is_tty = std::io::stderr().is_terminal();
            let theme_name =
                resolve_theme_from_clap(ui.theme.as_deref(), &plugin_config, &theme_path)?;
            run_tty_mode(
                &mut runtime,
                prompt,
                None,
                TtyModeOptions {
                    ui_policy,
                    is_terminal: stderr_is_tty,
                    theme_name,
                },
                A2aContext::default(),
                std::io::stderr(),
            )
            .await
            .map(|_| ())
        }
        // Refused at entry, before the build; it reports the same error so the
        // two paths cannot disagree.
        AgentMode::Headless => ensure_local_mode_served(mode),
    }
}

// endregion: --- Functions

// region:    --- Support

/// Refuse a mode the local `agent` entry point does not serve.
///
/// The headless mode is the A2A standing log: it stands on the A2A lanes this
/// entry point never opens, so a local run of it can only fail. The refusal
/// names the entry point that does serve it.
fn ensure_local_mode_served(mode: AgentMode) -> Result<()> {
    match mode {
        AgentMode::Headless => Err(Error::Custom(
            "headless mode serves the A2A standing log; run `agent a2a --mode headless`"
                .to_string(),
        )),
        AgentMode::Tui | AgentMode::Tty => Ok(()),
    }
}

/// Refuse a flag whose surface the selected mode does not have.
///
/// `--log-format` selects the headless log's line shape. The TTY transcript is
/// text by definition, so the flag has no meaning there and a run that passes
/// both is refused instead of silently ignoring one of them.
fn ensure_log_format_served(args: &AgentArgs) -> Result<()> {
    if args.mode == AgentMode::Tty && args.log_format.is_some() {
        return Err(Error::Custom(
            "--log-format serves the headless log; it cannot accompany --mode tty".to_string(),
        ));
    }
    Ok(())
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/agent.rs"]
mod agent_test;

// endregion: --- Tests
