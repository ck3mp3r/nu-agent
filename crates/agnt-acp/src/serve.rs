//! The ACP stdio server: connection setup, protocol handlers, and shutdown.

// region:    --- Modules

use std::sync::{Arc, Mutex as StdMutex};

use agent_client_protocol::schema::v1::{
    CancelNotification, CloseSessionRequest, CloseSessionResponse, DeleteSessionRequest,
    DeleteSessionResponse, InitializeRequest, InitializeResponse, ListSessionsRequest,
    ListSessionsResponse, LoadSessionRequest, NewSessionRequest, NewSessionResponse, PromptRequest,
    PromptResponse, ResumeSessionRequest, ResumeSessionResponse, SessionId,
    SessionInfo as AcpSessionInfo, SetSessionConfigOptionRequest,
};
use agent_client_protocol::{Agent, Stdio, on_receive_notification, on_receive_request};
use agnt_runtime::bus::{AgentEvent, AgentTx};
use agnt_runtime::config::{ModelsCache, PluginConfig};

use crate::{
    AcpError, AcpSessionManager, ClientFsState, DefaultRuntimeBuilder, Result, agent_capabilities,
    agent_info, handle_set_config_option, mcp_server_config, prompt_text, to_acp_error,
};

// endregion: --- Modules

// region:    --- Types

/// The session registry shared by every protocol handler.
///
/// The registry is shared by `Arc` alone: every method takes `&self` and holds
/// its own internal lock only for a lookup, so a long-running turn cannot block
/// `session/cancel`.
type SharedSessions = Arc<AcpSessionManager<DefaultRuntimeBuilder>>;

// endregion: --- Types

// region:    --- Public Functions

/// Serve the ACP protocol over stdio until the client disconnects.
///
/// `agent` selects the agent whose permissions overlay applies to every
/// session; `None` falls back to the configured default agent.
pub async fn serve(agent: Option<String>) -> Result<()> {
    // One ladder, one resolution: the config file the environment selects, then
    // every application path derived from it. The load below reads the file the
    // resolution names, so this entry point never re-derives a base.
    let loaded = PluginConfig::load_bootstrap();
    let paths = agnt_runtime::config::Paths::resolve_for_process(
        loaded
            .as_ref()
            .ok()
            .and_then(|config| config.paths.as_ref()),
    )
    .map_err(|err| AcpError::Config(format!("failed to resolve application paths: {err}")))?;
    agnt_runtime::logging::LogStore::retarget_process(&paths.log_dir);
    let grammar_stores =
        Arc::new(agnt_runtime::tools::handler::tree_sitter::GrammarStores::from_paths(&paths));
    let models_cache = match ModelsCache::load_from(&paths.models_cache_path) {
        Ok(cache) => Some(Arc::new(cache)),
        Err(err) => {
            log::debug!("models cache unavailable, advertising only the configured model: {err}");
            None
        }
    };
    let client_fs: Arc<StdMutex<Option<ClientFsState>>> = Arc::new(StdMutex::new(None));
    // The rig-memory store of each session is the store path the resolution
    // carries.
    let rig = agnt_runtime::session::RigStoreConfig::new(agnt_runtime::config::StoreType::Sqlite)
        .with_store_path(paths.store_path.clone());
    // Agent events are process-scoped, so they ride a standalone channel rather
    // than the per-session bus. Every session's plugins subscribe to it as the
    // session opens.
    let agent_tx = AgentTx::new("agent", 16);
    let sessions: SharedSessions = Arc::new(
        AcpSessionManager::new(rig, paths, tokio::runtime::Handle::current())
            .with_grammar_stores(grammar_stores)
            .with_models_cache(models_cache)
            .with_client_fs(Arc::clone(&client_fs))
            .with_agent_name(agent)
            .with_agent_channel(agent_tx.clone()),
    );
    let _ = agent_tx
        .send(AgentEvent::Started {
            mode: "acp".to_string(),
        })
        .await;

    let result = Agent
        .builder()
        .name("nu-agent")
        .on_receive_request(
            {
                let client_fs = Arc::clone(&client_fs);
                async move |request: InitializeRequest, responder, connection| {
                    *lock_client_fs(&client_fs) = Some(ClientFsState {
                        connection,
                        capabilities: request.client_capabilities.fs.clone(),
                    });
                    responder.respond(
                        InitializeResponse::new(request.protocol_version)
                            .agent_capabilities(agent_capabilities())
                            .agent_info(agent_info()),
                    )
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: NewSessionRequest, responder, _connection| {
                    let mcp_servers = request
                        .mcp_servers
                        .iter()
                        .filter_map(mcp_server_config)
                        .collect();
                    let result = sessions.new_session(request.cwd, mcp_servers).await;
                    match result {
                        Ok(session_id) => match sessions.config_options(&session_id).await {
                            Ok(options) => responder.respond(
                                NewSessionResponse::new(SessionId::new(session_id))
                                    .config_options(options),
                            ),
                            Err(err) => responder.respond_with_error(to_acp_error(err)),
                        },
                        Err(err) => responder.respond_with_error(to_acp_error(err)),
                    }
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: SetSessionConfigOptionRequest, responder, _connection| {
                    match handle_set_config_option(&sessions, request).await {
                        Ok(response) => responder.respond(response),
                        Err(err) => responder.respond_with_error(to_acp_error(err)),
                    }
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: PromptRequest, responder, connection| {
                    let session_id = request.session_id.to_string();
                    let prompt_text = prompt_text(&request.prompt);
                    // The turn runs in a spawned task. The dispatch loop must stay
                    // free to deliver `session/cancel` and the client's
                    // `session/request_permission` response while the turn is in
                    // flight; awaiting the turn here would deadlock both.
                    let turn_sessions = Arc::clone(&sessions);
                    let turn_connection = connection.clone();
                    connection.spawn(async move {
                        match turn_sessions
                            .prompt(&session_id, prompt_text, &turn_connection)
                            .await
                        {
                            Ok(stop_reason) => responder.respond(PromptResponse::new(stop_reason)),
                            Err(err) => responder.respond_with_error(to_acp_error(err)),
                        }
                    })?;
                    Ok(())
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: LoadSessionRequest, responder, connection| {
                    let result = sessions
                        .load_session(&request.session_id.to_string(), request.cwd, &connection)
                        .await;
                    match result {
                        Ok(response) => responder.respond(response),
                        Err(err) => responder.respond_with_error(to_acp_error(err)),
                    }
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: ResumeSessionRequest, responder, _connection| {
                    let result = sessions
                        .resume_session(&request.session_id.to_string(), request.cwd)
                        .await;
                    match result {
                        Ok(_) => responder.respond(ResumeSessionResponse::new()),
                        Err(err) => responder.respond_with_error(to_acp_error(err)),
                    }
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: CloseSessionRequest, responder, _connection| {
                    let result = sessions
                        .close_session(&request.session_id.to_string())
                        .await;
                    match result {
                        Ok(()) => responder.respond(CloseSessionResponse::new()),
                        Err(err) => responder.respond_with_error(to_acp_error(err)),
                    }
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |_request: ListSessionsRequest, responder, _connection| {
                    let listed = sessions
                        .list_sessions()
                        .into_iter()
                        .filter_map(|info| {
                            let cwd = sessions.get_session(&info.id)?.cwd().to_path_buf();
                            Some(AcpSessionInfo::new(SessionId::new(info.id), cwd))
                        })
                        .collect();
                    responder.respond(ListSessionsResponse::new(listed))
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let sessions = Arc::clone(&sessions);
                async move |request: DeleteSessionRequest, responder, _connection| {
                    let result = sessions
                        .delete_session(&request.session_id.to_string())
                        .await;
                    match result {
                        Ok(()) => responder.respond(DeleteSessionResponse::new()),
                        Err(err) => responder.respond_with_error(to_acp_error(err)),
                    }
                }
            },
            on_receive_request!(),
        )
        .on_receive_notification(
            {
                let sessions = Arc::clone(&sessions);
                async move |notification: CancelNotification, _connection| {
                    let result = sessions.cancel(&notification.session_id.to_string()).await;
                    if let Err(err) = result {
                        log::warn!("session/cancel failed: {err}");
                    }
                    Ok(())
                }
            },
            on_receive_notification!(),
        )
        .connect_to(Stdio::new())
        .await;

    // Best-effort shutdown: the pair is emitted on normal exit only. No
    // process-wide signal handler exists, so SIGTERM/SIGKILL produce no
    // emission.
    //
    // The sessions' own beats land before the stop is published: each live
    // session's session-class observer delivers what is queued and ends first,
    // so `on_agent_stopped` never pre-empts a resolution or turn-completed beat.
    // Then the stop reaches every live session's plugins, and ending them drains
    // the observers that carry it, one shared deadline across all of them.
    sessions.drain_session_observers().await;
    let reason = if result.is_ok() { "shutdown" } else { "error" };
    let _ = agent_tx
        .send(AgentEvent::Shutdown {
            reason: reason.to_string(),
        })
        .await;
    drop(agent_tx);
    sessions.shutdown_all().await;
    result?;

    Ok(())
}

// endregion: --- Public Functions

// region:    --- Support

/// The client's filesystem state, recovered if its writer panicked.
fn lock_client_fs(
    client_fs: &Arc<StdMutex<Option<ClientFsState>>>,
) -> std::sync::MutexGuard<'_, Option<ClientFsState>> {
    client_fs.lock().unwrap_or_else(|e| e.into_inner())
}

// endregion: --- Support
