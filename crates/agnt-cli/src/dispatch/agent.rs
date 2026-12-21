//! Agent runtime construction and mode dispatch for the CLI.

#[cfg(feature = "tty")]
use std::io::IsTerminal;
use std::sync::Arc;

use agnt_runtime::agent_context::AgentContext;
use agnt_runtime::config::defaults;
use agnt_runtime::config::vault::Vault;
use agnt_runtime::conversation::builder::{
    AgentRuntimeBuilder, BuildInput, ToolAssembly, assemble_tool_definitions,
};
use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_runtime::conversation::runtime_build::{
    RuntimeBuildParams, apply_persona_config, apply_persona_model, build_preamble_cache,
    build_runtime,
};
use agnt_runtime::plugin::{DisplayContext, EmbeddedEngine, HostServices};
use agnt_runtime::protocol::McpManagement;
use agnt_runtime::session::resolver::{
    DefaultSessionResolver, SessionResolutionInput, SessionResolver,
};
use agnt_runtime::tools::closure::{ClosureEvaluator, ClosureRegistry};
use agnt_runtime::tools::handler::McpToolRegistry;
use agnt_runtime::tools::mcp::config::{McpConfig, McpServerConfig};
use agnt_runtime::tools::mcp::runtime::McpRuntime;
use agnt_runtime::types::{ToolServer, ToolServerHandle};
use agnt_runtime::utils::process_env;
use nu_protocol::{Signals, Span};

use crate::AgentArgs;
use crate::UiArgs;
use crate::error::{Error, Result};
use crate::mode::{A2aContext, TuiHydrationInput, TuiModeOptions, run_tui_mode};
#[cfg(feature = "tty")]
use crate::mode::{TerminalLoop, TtyModeOptions, opens_loop, run_tty_loop_mode, run_tty_mode};

use super::config::init_highlight_languages;
use super::mode_policy::ModePolicy;
use super::permissions::resolve_effective_permissions_from_clap;
use super::persona::resolve_persona_from_clap;

// region:    --- Functions

/// Build the runtime from clap args and dispatch to the selected mode.
///
/// `prompt` is `Some` for a single turn (positional arg or piped stdin) and
/// `None` when no prompt was handed in. The mode is the one the flags, the
/// environment, or config.toml resolved (`--mode`, then `AGENT_MODE`, then the
/// `mode` key, then `tui`); no part of this path infers it from the terminal
/// state.
///
/// A mode this entry point does not serve is refused here, before any startup:
/// no run of a mode that cannot use it starts one.
pub async fn run_agent(args: &AgentArgs, prompt: Option<String>, ui: &UiArgs) -> Result<()> {
    // Discovery comes first: the file the ladder selects carries both the `mode`
    // key the surface selection reads and the `[paths]` values the full
    // resolution below applies.
    let discovery = agnt_runtime::config::Paths::resolve_for_process(None)
        .map_err(|e| Error::Custom(format!("Failed to resolve application paths: {e}")))?;
    let mode = args.resolve_mode(&process_env(), &discovery.config_path)?;
    mode.ensure_local_entry_served()?;
    args.ensure_log_format_served(mode)?;
    let cwd = std::env::current_dir()
        .map_err(|e| Error::Custom(format!("Failed to resolve working directory: {e}")))?;
    let ui_policy = args.ui_policy(mode);

    let session_id = args.session.clone();

    let (mut config, plugin_config) = args.resolve_config(&discovery.config_path, false)?;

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

    // Create the tool server handle ONCE — both builtins and MCP servers register into it.
    let tool_server_handle = ToolServer::new().run();

    // The MCP connect runs off the startup path. The session composes with no
    // MCP runtime, an empty registry, and a projection of connecting rows; the
    // batch joins the session when it lands. The TUI folds it in through its
    // loop, and the terminal modes wait for it before their first turn.
    let max_tool_result_bytes = config
        .max_tool_result_bytes
        .unwrap_or(defaults::MAX_TOOL_RESULT_BYTES);
    let mut mcp_connect = spawn_mcp_connect(
        &tool_server_handle,
        &mcp_config.mcp,
        Some(cwd.as_path()),
        max_tool_result_bytes,
        plugin_config.vault.as_ref(),
    );

    let mcp_lifecycle_projection =
        agnt_runtime::tools::mcp::runtime::connecting_projection(&mcp_config.mcp);

    let mcp_registry = McpToolRegistry::empty();

    // The default mode never starts an A2A server, so no peer tools are registered.
    let ToolAssembly {
        tool_definitions,
        baseline_tool_definitions,
        available_agents,
    } = assemble_tool_definitions(
        &closure_registry,
        &agents_config,
        &[],
        &cwd,
        &paths.agents_dir,
        Vec::new(),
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
        max_tool_result_bytes,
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
        mcp_runtime: None,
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

    // The live TUI frame folds the batch in while it draws, so it takes the
    // receiver; every other mode waits for the batch before its first turn, so
    // a server that comes up is in the registry before that turn asks.
    if !mode.is_tui() {
        settle_mcp_connect(&mut runtime, mcp_connect.take()).await;
    }

    match mode {
        AgentMode::Tui => {
            let theme_name = ui.theme_name(&plugin_config, &theme_path)?;
            run_tui_mode(
                runtime,
                prompt,
                None,
                ui_policy,
                TuiHydrationInput {
                    should_hydrate: session_resolution.should_hydrate_transcript,
                    initial_records: session_resolution.initial_records,
                },
                TuiModeOptions {
                    a2a: A2aContext::default(),
                    theme_name,
                    mcp_connect,
                },
            )
            .await
            .map(|_| ())
        }
        #[cfg(feature = "tty")]
        AgentMode::Tty => {
            // TTY mode is the transcript as text: the TUI's message blocks, tool
            // cards, reasoning rail and spacing, painted on stderr. A run without
            // a terminal (a pipe, a redirect) degrades to the same frame with no
            // colour and no live row rather than failing: the prompt is the one
            // the caller already handed in.
            let stderr_is_tty = std::io::stderr().is_terminal();
            let theme_name = ui.theme_name(&plugin_config, &theme_path)?;
            let options = TtyModeOptions {
                ui_policy,
                is_terminal: stderr_is_tty,
                theme_name,
            };
            // A run with nothing handed in and a terminal to read keys from is the
            // interactive session: the loop hosts it and owns the runtime across
            // every turn the user asks for. A prompt on the command line, one piped
            // in on stdin, or no terminal keeps the landed single turn.
            if opens_loop(prompt.as_deref(), std::io::stdin().is_terminal()) {
                run_tty_loop_mode(
                    &mut runtime,
                    options,
                    A2aContext::default(),
                    std::io::stderr(),
                    TerminalLoop,
                )
                .await
                .map(|_| ())
            } else {
                run_tty_mode(
                    &mut runtime,
                    prompt,
                    None,
                    options,
                    A2aContext::default(),
                    std::io::stderr(),
                )
                .await
                .map(|_| ())
            }
        }
        #[cfg(not(feature = "tty"))]
        AgentMode::Tty => mode.ensure_local_entry_served(),
        // Refused at entry, before the build; it reports the same error so the
        // two paths cannot disagree.
        AgentMode::Headless => mode.ensure_local_entry_served(),
    }
}

// endregion: --- Functions

// region:    --- MCP connect

/// Capacity of the channel the background connect leaves its batch on: one
/// connect per session, one batch.
const MCP_CONNECT_CAPACITY: usize = 1;

/// Spawn the MCP connect off the startup path and hand back the channel its
/// batch arrives on. `None` when the config lists no server: nothing is
/// spawned and the session carries no MCP state.
fn spawn_mcp_connect(
    tool_server_handle: &ToolServerHandle,
    servers: &[McpServerConfig],
    caller_cwd: Option<&std::path::Path>,
    max_tool_result_bytes: usize,
    vault: Option<&Arc<Vault>>,
) -> Option<tokio::sync::mpsc::Receiver<McpRuntime>> {
    if servers.is_empty() {
        return None;
    }

    let handle = tool_server_handle.clone();
    let servers = servers.to_vec();
    let caller_cwd = caller_cwd.map(std::path::Path::to_path_buf);
    let vault = vault.cloned();
    let (tx, rx) = tokio::sync::mpsc::channel(MCP_CONNECT_CAPACITY);

    tokio::spawn(async move {
        // A batch-level failure stands in for the whole batch: every enabled
        // server is down with the reason, so the attach still runs and the rows
        // say why. No connect outcome may stop the session.
        let batch = match agnt_runtime::tools::mcp::runtime::connect_servers(
            &handle,
            &servers,
            caller_cwd.as_deref(),
            max_tool_result_bytes,
            vault.as_ref(),
            agnt_runtime::tools::mcp::runtime::CONNECT_DEADLINE,
        )
        .await
        {
            Ok(batch) => batch,
            Err(message) => {
                log::warn!("MCP connect failed for the whole batch: {message}");
                agnt_runtime::tools::mcp::runtime::failed_connect_batch(&servers, &message)
            }
        };
        let _ = tx.send(batch).await;
    });

    Some(rx)
}

/// Fold a spawned connect into the runtime before the first turn: the batch
/// waits for its connect, and a batch that cannot attach is logged rather than
/// fatal.
async fn settle_mcp_connect<R: McpManagement>(
    runtime: &mut R,
    connect: Option<tokio::sync::mpsc::Receiver<McpRuntime>>,
) {
    let Some(mut rx) = connect else {
        return;
    };
    let Some(batch) = rx.recv().await else {
        log::warn!("the MCP connect ended without a batch");
        return;
    };
    if let Err(e) = runtime.attach_mcp_connect_batch(batch) {
        log::warn!("the MCP connect batch did not attach: {e}");
    }
}

// endregion: --- MCP connect

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/dispatch/agent.rs"]
mod agent_test;

#[cfg(test)]
#[path = "../../test/dispatch/mcp_connect.rs"]
mod mcp_connect_test;

// endregion: --- Tests
