//! Interactive TUI execution mode for the `agent` CLI.

use std::collections::HashMap;
use std::io::IsTerminal;
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockWriteGuard};

use agnt_a2a::{AgentCard, Peer, PeerCache, PeerDiscovery, Skill, mdns_instance_name};
use agnt_runtime::bus::{AgentTx, OneshotTx};
use agnt_runtime::catalog::PickerCatalogSource;
use agnt_runtime::conversation::contracts::{DecisionSource, PluginSession, RuntimeAccess};
use agnt_runtime::orchestrator::{AgentSwitchHook, LoopConfig, run};
use agnt_runtime::protocol::McpManagement;
use agnt_runtime::protocol::contracts::CoreRuntime;
use agnt_runtime::protocol::event::PermissionDecision;
use agnt_runtime::protocol::model_switching::ModelSwitching;
use agnt_runtime::protocol::picker::AgentPickerOption;
use agnt_runtime::session::management::{SessionPersistence, SessionState};
use agnt_tty::policy::UiPolicy;
use agnt_tui::TuiInteractiveUi;
use agnt_tui::platform::terminal::TerminalLifecycle;
use agnt_tui::runtime::{AnsiTerminalBackend, TuiRuntimeRenderer};
use agnt_tui::state::ActivePicker;
use serde_json::Value;

use crate::error::{Error, Result};

use super::{
    AgentLifecycle, TaskTerminalRow, TuiHydrationInput, TuiModeOptions, run_with_agent_lifecycle,
};

// region:    --- Types

/// Keeps the A2A agent card, the peer-cache self entry, and the mDNS
/// registration in sync after an agent switch.
#[derive(Clone)]
struct TuiAgentSwitchHook {
    card_handle: Option<Arc<RwLock<AgentCard>>>,
    cache: Option<Arc<PeerCache>>,
    self_port: Option<u16>,
    discovery: Option<Arc<Mutex<PeerDiscovery>>>,
    mesh_key: Option<String>,
}

impl AgentSwitchHook for TuiAgentSwitchHook {
    fn on_agent_switch(&self, name: String, description: Option<String>, _icon: Option<String>) {
        let Some(card_handle) = self.card_handle.as_ref() else {
            // No A2A card to update; nothing further to do here.
            return;
        };
        let mut card = lock_card(card_handle);
        let old_name = card.name.clone();
        let skill = Skill::from_persona(&name, description.as_deref());
        let new_card = card.rebuilt_with(&name, description.as_deref(), vec![skill]);
        *card = new_card.clone();
        // Update the peer cache self-entry so agent_list reflects the new name.
        if let (Some(cache), Some(port)) = (self.cache.as_ref(), self.self_port) {
            cache.remove(&old_name);
            cache.add_or_update(Peer {
                name: name.clone(),
                url: card.url.clone(),
                host: "127.0.0.1".to_string(),
                port,
                card: Some(card.clone()),
                discovered_at: std::time::Instant::now(),
            });
        }
        // Re-register mDNS with the new name so other agents discover the change.
        if let (Some(discovery), Some(mesh_key)) = (self.discovery.as_ref(), self.mesh_key.as_ref())
        {
            let mut d = lock_discovery(discovery);
            let old_fullname = d.fullname().map(|s| s.to_string());
            if let Some(old_fullname) = &old_fullname
                && let Some(port) = self.self_port
            {
                let new_mdns_name = mdns_instance_name(&old_name, &name, port);
                d.rename(old_fullname, &new_mdns_name, port, &card, mesh_key);
            }
        }
    }
}

// endregion: --- Types

/// Run the interactive TUI.
///
/// The interactive loop reads prompts from the TUI input pane.
pub async fn run_tui_mode<T>(
    mut runtime: T,
    prompt: Option<String>,
    context: Option<String>,
    ui_policy: UiPolicy,
    hydration: TuiHydrationInput,
    options: TuiModeOptions,
) -> Result<Value>
where
    T: CoreRuntime
        + McpManagement
        + ModelSwitching
        + SessionPersistence
        + SessionState
        + DecisionSource
        + RuntimeAccess
        + PickerCatalogSource
        + PluginSession
        + agnt_runtime::plugin::PluginLoadSource
        + agnt_runtime::plugin::PluginLoadTarget
        + agnt_runtime::protocol::ToolPermissionSnapshot
        + Send
        + 'static,
{
    require_tui_preconditions(prompt.is_some())?;

    // Agent events are process-scoped: the channel exists once, and the session's
    // plugins subscribe to it before the start is published.
    let agent_tx = AgentTx::new("agent", 16);
    let session = runtime.observe_session_events();
    let observers = runtime
        .observe_agent_events(&agent_tx)
        .into_iter()
        .collect();
    let agent_lifecycle = AgentLifecycle::start(agent_tx, "tui", session, observers).await;

    run_with_agent_lifecycle(agent_lifecycle, "completed", || {
        run_tui_mode_inner(runtime, prompt, context, ui_policy, hydration, options)
    })
    .await
}

/// The TUI body, without the process-wide agent lifecycle.
async fn run_tui_mode_inner<T>(
    mut runtime: T,
    _prompt: Option<String>,
    _context: Option<String>,
    _ui_policy: UiPolicy,
    hydration: TuiHydrationInput,
    options: TuiModeOptions,
) -> Result<Value>
where
    T: CoreRuntime
        + McpManagement
        + ModelSwitching
        + SessionPersistence
        + SessionState
        + DecisionSource
        + RuntimeAccess
        + PickerCatalogSource
        + PluginSession
        + agnt_runtime::plugin::PluginLoadSource
        + agnt_runtime::plugin::PluginLoadTarget
        + agnt_runtime::protocol::ToolPermissionSnapshot
        + Send
        + 'static,
{
    // Set up the interactive permission pending map for TUI mode.
    // This Arc is shared between the worker thread (via InteractivePermissionResolver)
    // and the main thread (via the orchestrator's permission poll loop).
    let pending: Arc<Mutex<HashMap<String, OneshotTx<PermissionDecision>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    runtime = runtime.with_decision_source(Some(Arc::clone(&pending)));

    let mut terminal_lifecycle =
        TerminalLifecycle::new(AnsiTerminalBackend::new(std::io::stderr()));

    let (columns, rows) = crossterm::terminal::size().unwrap_or((120, 30));

    let runtime_renderer = TuiRuntimeRenderer::new_live(
        columns,
        rows,
        runtime.display_context(),
        runtime.preview_refresher(),
    )
    .map_err(|err| Error::Custom(format!("Failed to initialize TUI renderer: {err}")))?;

    let mut tui_ui = TuiInteractiveUi::new(runtime_renderer);
    tui_ui.set_theme(options.theme_name);
    tui_ui.set_clipboard_mode(options.clipboard_mode);
    // Create the persistence channel: the render loop forwards picker theme
    // selections over this channel; the receiving task saves them fire-and-forget.
    let (theme_persist_tx, mut theme_persist_rx) = tokio::sync::mpsc::channel::<String>(8);
    tui_ui.set_theme_persist_tx(theme_persist_tx);
    let theme_path = runtime.paths().theme_path.clone();
    tokio::spawn(async move {
        while let Some(name) = theme_persist_rx.recv().await {
            // Normalize to the canonical kebab-case form so the preference file
            // always stores `{"theme": "catppuccin-<flavor>"}` regardless of
            // the upstream spelling (the picker emits Debug-format names).
            let Some(kebab) =
                agnt_render::ThemeName::from_name(&name).map(|n| n.kebab_name().to_string())
            else {
                continue;
            };
            let pref = agnt_runtime::theme_pref::ThemePreference { theme: Some(kebab) };
            if let Err(e) = pref.save_to(&theme_path) {
                log::warn!("Failed to persist theme preference: {e}");
            }
        }
    });
    let active_model = runtime.active_model();
    let provider_name = runtime.provider_name();
    let model_name = runtime.model();
    log::info!(
        "tui: starting on {} (model {model_name}, provider {provider_name})",
        active_model.identity()
    );
    tui_ui.set_active_model(active_model.clone());
    tui_ui.set_instance_log_path(agnt_runtime::logging::LogStore::instance_path());
    let model_picker_catalog = runtime
        .startup_plugin_config()
        .map(|config| config.model_picker_catalog(&active_model))
        .unwrap_or_default();
    tui_ui.set_picker_options(ActivePicker::Model, model_picker_catalog);
    let agent_picker_catalog = runtime
        .available_agent_summaries()
        .iter()
        .map(AgentPickerOption::from)
        .collect();
    tui_ui.set_picker_options(ActivePicker::Agent, agent_picker_catalog);
    // Populate session picker from session store
    {
        let cwd = runtime
            .mcp_caller_cwd()
            .unwrap_or(std::path::Path::new("."));
        let sessions = runtime.list_sessions(cwd).await;
        match sessions {
            Ok(sessions) => {
                let options: Vec<agnt_tui::state::PickerOption> = sessions
                    .into_iter()
                    .map(agnt_tui::state::PickerOption::from)
                    .collect();
                tui_ui.set_picker_options(ActivePicker::Session, options);
            }
            Err(e) => {
                log::warn!("Failed to list sessions for picker: {e}");
            }
        }
    }
    let cycle_names: Vec<String> = runtime
        .available_agent_summaries()
        .iter()
        .map(|s| s.name.clone())
        .collect();
    tui_ui.set_agent_cycle_names(cycle_names);
    if let Some(identity) = runtime.agent_identity() {
        tui_ui.set_active_agent_identity(identity);
    }
    tui_ui.set_active_persona_icon(RuntimeAccess::agent_icon(&runtime).map(|s| s.to_string()));
    let caller_cwd = runtime.mcp_caller_cwd().map(|p| p.to_path_buf());
    tui_ui.set_repo_branch_caller_cwd(caller_cwd.clone());
    match caller_cwd {
        Some(cwd) => {
            let skills = agnt_runtime::protocol::skills::discover_skill_catalog_for_cwd(&cwd);
            tui_ui.set_skills_projection(skills);
        }
        None => tui_ui.mark_skills_discovery_failed(),
    }
    tui_ui.set_mcp_lifecycle_projection(runtime.mcp_lifecycle_projection().to_vec());
    tui_ui.set_llm_visible_mcp_tool_count(runtime.llm_visible_mcp_tool_count());
    // The per-server count and name events are published before the render loop
    // subscribes to the UI-state channel, so they are dropped. Push them here
    // instead, after the projection: `set_mcp_servers` retains counts and names
    // only for servers the projection lists.
    for (server_name, names) in runtime.llm_visible_mcp_tool_names_by_server() {
        tui_ui.set_mcp_visible_tool_count_by_server_name(&server_name, names.len());
        tui_ui.set_mcp_visible_tool_names_by_server_name(&server_name, names);
    }
    tui_ui.set_context_window_max_tokens(runtime.max_context_tokens());

    tui_ui.show_startup_logo();

    // The bridged external-task and completion channels are `tokio::sync`
    // receivers. They are passed directly into `LoopConfig`, and the
    // orchestrator `select!`s over them. The task-cancel channel stays raw: it
    // carries only IDs, so nothing needs converting.
    let task_cancel_rx = options.a2a.task_cancel_rx;
    let external_task_rx = options.a2a.external_task_rx;
    let external_completion_rx = options.a2a.external_completion_rx;
    let external_task_store = options.a2a.gate.clone();

    // Auto-complete or auto-fail A2A tasks from turn-outcome events on the
    // lifecycle concern. The session stage publishes `LifecycleEvent::TaskCompleted`
    // on success and `LifecycleEvent::TaskFailed` on error/cancellation, each
    // carrying the task ID. A background task reads these and transitions the task.
    if let Some(store) = &options.a2a.task_store {
        let store = Arc::clone(store);
        let bus = runtime.bus_handle();
        tokio::spawn(async move {
            let mut turn_rx = bus.lifecycle().subscribe();
            loop {
                match turn_rx.recv().await {
                    Ok(event) => event.apply_terminal(&store),
                    Err(agnt_runtime::bus::ReceiveError::Closed) => break,
                    Err(_) => {}
                }
            }
        });
    }

    // Build the on_agent_switch hook for A2A card updates.
    // Always built (regardless of A2A status) so the persona icon can be
    // updated on agent switch even when A2A is disabled.
    let on_agent_switch = TuiAgentSwitchHook {
        card_handle: options.a2a.card_handle,
        cache: options.a2a.cache.clone(),
        self_port: options.a2a.self_port,
        discovery: options.a2a.discovery.clone(),
        mesh_key: options.a2a.mesh_key.clone(),
    };

    terminal_lifecycle
        .enter()
        .map_err(|e| Error::Custom(format!("Failed to enter terminal raw mode: {e}")))?;

    // The plugins the session's directory declares have no outcome yet: seed
    // their `loading` rows here, before the render loop subscribes, and let the
    // live facts resolve each one as the background load lands.
    tui_ui.set_plugin_pending(runtime.plugin_declared_names());

    let (runtime, result) = if hydration.should_hydrate {
        // The startup `HydrateTranscript` event is published before the render
        // loop subscribes to the UI-state channel, so it is dropped. Push the
        // persisted transcript directly, before `make_render_loop_spawner`
        // moves the coordinator into the render loop.
        tui_ui.hydrate_transcript(hydration.initial_records.clone());
        let config = LoopConfig::default()
            .with_bus(runtime.bus_handle())
            .with_mcp_connect_rx(options.mcp_connect)
            .with_hydration(hydration.initial_records)
            .with_interactive_pending(Some(Arc::clone(&pending)))
            .with_task_cancel_rx(task_cancel_rx)
            .with_external_task_rx(external_task_rx)
            .with_external_completion_rx(external_completion_rx)
            .with_external_task_store(external_task_store.clone())
            .with_plugin_commands(runtime.plugin_commands())
            .with_event_sink(tui_ui.make_render_loop_spawner(runtime.bus_handle()))
            .with_on_agent_switch(on_agent_switch);
        run(runtime, config).await
    } else {
        let config = LoopConfig::default()
            .with_bus(runtime.bus_handle())
            .with_mcp_connect_rx(options.mcp_connect)
            .with_interactive_pending(Some(Arc::clone(&pending)))
            .with_task_cancel_rx(task_cancel_rx)
            .with_external_task_rx(external_task_rx)
            .with_external_completion_rx(external_completion_rx)
            .with_external_task_store(external_task_store.clone())
            .with_plugin_commands(runtime.plugin_commands())
            .with_event_sink(tui_ui.make_render_loop_spawner(runtime.bus_handle()))
            .with_on_agent_switch(on_agent_switch);
        run(runtime, config).await
    };

    let _ = terminal_lifecycle.restore();

    // The session is over: give the session-class observer the bounded moment its
    // queued observations need before the process exits. A loop that handed no
    // runtime back never reached that point, so it logs that the observations
    // could not land.
    match runtime {
        Some(mut runtime) => runtime.shutdown_plugins().await,
        None => {
            log::warn!(
                "the session's plugin observations were not drained: the orchestrator loop handed no runtime back"
            );
        }
    }
    result.map_err(Error::from)
}

// region:    --- Support

/// Refuse a TUI run whose preconditions the terminal does not meet.
///
/// The TUI paints the terminal full-screen and reads its prompts from its own
/// input pane, so it needs a terminal on both streams and has no room for a
/// prompt handed in from outside. Neither gap is a fallback: the run is refused
/// by name, and the caller reruns in `--mode tty` when that is what it wanted.
fn require_tui_preconditions(prompt_handed_in: bool) -> Result<()> {
    if prompt_handed_in {
        return Err(Error::Custom(
            "the TUI reads its prompts from its input pane; rerun with --mode tty to send one prompt"
                .to_string(),
        ));
    }
    if std::io::stdin().is_terminal() && std::io::stderr().is_terminal() {
        return Ok(());
    }
    Err(Error::Custom(
        "the TUI needs a terminal on stdin and stderr; rerun with --mode tty for a piped or redirected run"
            .to_string(),
    ))
}

/// The server's live card, recovered if a writer panicked mid-swap.
fn lock_card(card_handle: &Arc<RwLock<AgentCard>>) -> RwLockWriteGuard<'_, AgentCard> {
    card_handle.write().unwrap_or_else(|e| e.into_inner())
}

/// The discovery backend, recovered if a caller panicked mid-restart.
fn lock_discovery(discovery: &Arc<Mutex<PeerDiscovery>>) -> MutexGuard<'_, PeerDiscovery> {
    discovery.lock().unwrap_or_else(|e| e.into_inner())
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../test/mode/tui.rs"]
mod tui_test;

// endregion: --- Tests
