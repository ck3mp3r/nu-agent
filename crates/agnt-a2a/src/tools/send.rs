use std::future::Future;

use serde_json::Value;

use super::refresh::PeerRefresher;
use super::{A2aToolContext, ToolResult};
use crate::*;

#[cfg(test)]
#[path = "../../test/tools/send_context.rs"]
mod send_context_test;

#[cfg(test)]
#[path = "../../test/tools/send_completion.rs"]
mod send_completion_test;

#[cfg(test)]
#[path = "../../test/tools/send_retry.rs"]
mod send_retry_test;

pub(crate) const SEND_CONTEXT_RULE: &str = "contextId must be copied exactly and completely from a prior send result — never truncate or alter it; omit the parameter for a fresh session, and do not reuse an id across fresh sends";

/// The `contextId` a send puts on the wire, or a refusal.
///
/// An explicit id is forwarded verbatim: the caller owns the round-trip. An
/// empty or whitespace-only id is refused before any HTTP call — it names no
/// context, and carrying it would append the send to one shared empty-id
/// lineage. An omitted id stays omitted: the target boundary mints (spec
/// §3.4.1).
pub(crate) fn resolve_send_context(param: Option<&str>) -> Result<Option<String>, String> {
    match param {
        Some(id) if id.trim().is_empty() => Err(SEND_CONTEXT_RULE.to_string()),
        Some(id) => Ok(Some(id.to_string())),
        None => Ok(None),
    }
}

/// The completion event for `task`, or `None` when it binds to no task this
/// watcher subscribed to.
///
/// The watcher owns the id it subscribed to, so a record naming any other task
/// is refused here, before it can leave this boundary: nothing downstream can
/// tell a spliced record from a real one once it has reached the loop.
fn completion_event(
    task: Task,
    agent_name: &str,
    subscribed_task_id: &str,
) -> Option<A2aCompletionEvent> {
    match crate::identity::accept_task_binding(subscribed_task_id, &task.id) {
        Ok(()) => Some(A2aCompletionEvent {
            task,
            agent_name: agent_name.to_string(),
        }),
        Err(refusal) => {
            log::warn!("dropping A2A completion for task {subscribed_task_id}: {refusal}");
            None
        }
    }
}

// region:    --- Send attempt and refresh

/// One network attempt to deliver a message to a peer URL.
///
/// Injected so the failure-triggered refresh and its one retry are driven
/// without a socket: production uses [`ClientSendTransport`], tests a stub.
pub(crate) trait SendTransport {
    /// Post `message` to the agent served at `url`.
    fn deliver(
        &self,
        url: &str,
        message: Message,
        context_id: Option<String>,
    ) -> impl Future<Output = core::result::Result<Task, A2aError>> + Send;
}

/// A task a peer accepted, and the URL that accepted it.
pub(crate) struct SentTask {
    pub task: Task,
    pub url: String,
}

/// Send `message` to `target`, refreshing the peer and retrying once when the
/// cached URL refuses the connection or times out.
///
/// The cache is keyed by the mDNS instance name, and a respawned peer registers
/// the same name on a new ephemeral port. A transport failure is therefore the
/// one fact a send sees that the cache cannot: the entry is stale. The refresh
/// re-resolves the name through discovery, the cache takes the refreshed entry
/// under that name, and the retry goes to its URL — once, never in a loop.
///
/// A failure that is not a transport failure is a live peer refusing the
/// request, so it is returned untouched and nothing is refreshed.
pub(crate) async fn send_with_refresh<T, R>(
    target: &str,
    cached_url: &str,
    transport: &T,
    refresher: Option<&R>,
    cache: &PeerCache,
    message: Message,
    context_id: Option<String>,
) -> core::result::Result<SentTask, String>
where
    T: SendTransport + Sync,
    R: PeerRefresher + Sync,
{
    match transport
        .deliver(cached_url, message.clone(), context_id.clone())
        .await
    {
        Ok(task) => Ok(SentTask {
            task,
            url: cached_url.to_string(),
        }),
        Err(error) if is_stale_peer_error(&error) => {
            log::warn!(
                "A2A send to '{target}' failed at {cached_url}: {error} — refreshing the peer entry"
            );
            let Some(refresher) = refresher else {
                return Err(format!("A2A error: {error}"));
            };
            let refreshed = refresher.refresh(target).await.ok_or_else(|| {
                format!(
                    "A2A error: agent '{target}' did not answer at {cached_url} ({error}): the peer refresh found no entry"
                )
            })?;

            cache.add_or_update(refreshed.clone());
            let url = refreshed.url;

            let task = transport
                .deliver(&url, message, context_id)
                .await
                .map_err(|error| format!("A2A error: {error}"))?;
            Ok(SentTask { task, url })
        }
        Err(error) => Err(format!("A2A error: {error}")),
    }
}

pub(crate) async fn handle(ctx: A2aToolContext, params: Value) -> ToolResult {
    let target = params
        .get("target")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing required parameter: 'target'".to_string())?;
    let text = params
        .get("text")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing required parameter: 'text'".to_string())?;
    let context_id = resolve_send_context(params.get("contextId").and_then(|v| v.as_str()))
        .map_err(|rule| format!("Invalid 'contextId': {rule}"))?;

    let peer = ctx
        .cache
        .get(target)
        .ok_or_else(|| format!("Agent '{target}' not found"))?;

    let message = Message {
        role: Role::User,
        parts: vec![Part::Text {
            text: text.to_string(),
        }],
        message_id: uuid::Uuid::new_v4().to_string(),
        extensions: None,
        metadata: None,
    };

    let transport = ClientSendTransport {
        client: ctx.client.clone(),
        sender_url: ctx.own_card.url.clone(),
    };

    let sent = send_with_refresh(
        target,
        &peer.url,
        &transport,
        ctx.refresher.as_deref(),
        &ctx.cache,
        message,
        context_id,
    )
    .await?;
    let task = sent.task;

    // ── Background SSE watcher ──────────────────────────────────────
    // Bound to the URL that actually accepted the task: a send that rode a
    // refreshed peer must be watched there, not at the stale cached URL.
    let agent_name = target.to_string();
    let client = ctx.client.clone();
    let url = sent.url;
    let task_id = task.id.clone();

    if let Some(completion_tx) = ctx.completion_tx.clone()
        && let Some(runtime_handle) = ctx.runtime_handle.clone()
    {
        runtime_handle.spawn(async move {
            loop {
                match client.subscribe_task(&url, &task_id).await {
                    Ok(final_task) => {
                        if let Some(event) = completion_event(final_task, &agent_name, &task_id)
                            && let Err(e) = completion_tx.send(event).await
                        {
                            log::warn!("failed to send A2A completion event: {e}");
                        }
                        break;
                    }
                    Err(e) => {
                        // Check if the task completed between subscribe failures
                        match get_task(&client, &url, &task_id).await {
                            Ok(task) if task.status.state.is_terminal() => {
                                if let Some(event) = completion_event(task, &agent_name, &task_id) {
                                    let _ = completion_tx.send(event).await;
                                }
                                break;
                            }
                            Ok(_) => {
                                // Still WORKING — retry subscribe
                                log::warn!(
                                    "SSE connection dropped for task {task_id}, retrying..."
                                );
                                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                                continue;
                            }
                            Err(get_e) => {
                                log::warn!(
                                    "SSE watcher fail for {task_id}: {e}. get_task: {get_e}"
                                );
                                break;
                            }
                        }
                    }
                }
            }
        });
    }

    Ok(serde_json::json!({
        "taskId": task.id,
        "contextId": task.context_id,
        "status": "sent",
        "message": format!("Task sent to {target}. You will be notified when it completes."),
    }))
}

// region:    --- Support

/// Whether `error` says the peer's cached URL is stale.
///
/// Only a transport failure means the URL itself is gone. Every other error is
/// the peer answering — a refusal, a bad body, an internal error — and a refresh
/// would not change it.
fn is_stale_peer_error(error: &A2aError) -> bool {
    matches!(error, A2aError::ConnectionRefused(_) | A2aError::Timeout(_))
}

/// Production [`SendTransport`] over the shared A2A HTTP client.
struct ClientSendTransport {
    client: A2aClient,
    sender_url: String,
}

impl SendTransport for ClientSendTransport {
    fn deliver(
        &self,
        url: &str,
        message: Message,
        context_id: Option<String>,
    ) -> impl Future<Output = core::result::Result<Task, A2aError>> + Send {
        // Fire-and-forget: the SSE watcher reports completion, so the request
        // must not block (spec §3.2.2).
        let configuration = SendMessageConfiguration {
            return_immediately: Some(true),
            accepted_output_modes: None,
        };
        let client = self.client.clone();
        let sender_url = self.sender_url.clone();

        async move {
            send_task(
                &client,
                url,
                message,
                Some(sender_url),
                context_id,
                Some(configuration),
            )
            .await
        }
    }
}

// endregion: --- Support
