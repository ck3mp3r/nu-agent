//! Conversation turn execution using agent hooks.
//!
//! This module provides `execute_turn` which handles a single conversation turn:
//! sending user input to the LLM, executing tool calls via hooks, and returning
//! the final response. Permission and lifecycle events flow to consumers through
//! the shared `Bus`; core never threads a render handle through the turn.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use agnt_kernel::{InferenceId, StopCause};

use crate::config::defaults;
use crate::hook::agent_hook::HookState;
use crate::hook::chain::{HookChain, HookEnv};
use crate::hook::permission_resolver::AsyncPermissionResolver;
use crate::hook::prompt_anchor::PromptAnchor;
use crate::hook::turn_tools::TurnToolRecord;
use crate::types::{Message, Text, ToolCall, UserContent};
use agnt_kernel::NoticeKind;
use agnt_kernel::bus::NarrationEvent;

use super::context::{TurnContext, TurnInput};
use super::error;
use super::error::TurnError;
use super::executor;
use super::reasoning::ReasoningDelivery;
use super::store::TurnMemory;
use crate::conversation::turn::token_estimate;

// region:    --- Modules

mod attempt;
mod drain;
mod prompt_config;

use attempt::AttemptStart;
use prompt_config::{AgentPromptConfig, build_agent_and_stream};

// endregion: --- Modules

/// Default max tool turns when config doesn't specify a limit.
/// Matches v1 "unlimited" semantics with a practical upper bound.
pub(super) const DEFAULT_MAX_TURNS: u32 = 256;

/// How long the stream loop keeps draining after a bus cancel signal.
///
/// rig's stop path answers the in-flight tool batch into the run before it
/// cancels, so the drain is what keeps that work: the settled tool results
/// reach the `Cancelled` history instead of being dropped with the stream.
pub(super) const CANCEL_GRACE: Duration = Duration::from_secs(2);

/// Result of a successful conversation turn
#[derive(Debug)]
pub struct TurnResult {
    /// Final text response from the agent
    pub text: String,
    /// Token usage statistics
    pub usage: rig::completion::request::Usage,
    /// Complete message history (optional)
    pub messages: Option<Vec<Message>>,
    /// Number of tool calls executed during this turn
    pub tool_call_count: usize,
    /// Whether text deltas were emitted during streaming
    pub deltas_emitted: bool,
    /// Whether the turn was cancelled via cancel_token
    pub cancelled: bool,
    /// The cancellation reason when the turn was cancelled by a hook stop
    /// (e.g. doom-loop stop). `None` for bus-cancel and normal completion.
    pub cancel_reason: Option<String>,
    pub stop_cause: Option<StopCause>,
    /// The completion call the hook streamed last, minted when that call began.
    /// The tail delta a call that streamed none owes is published under it.
    pub last_inference: InferenceId,
    /// Last sub-call's total_tokens from the hook.
    /// This is the per-sub-call value representing actual context window usage,
    /// NOT the aggregated total across all sub-calls in this turn.
    pub last_total_tokens: u64,
    /// History snapshot from hook, captured before the last LLM call.
    /// Populated from `HookChain::last_known_history()` Arc after the turn completes.
    /// The retry loop reads it to decide whether a retry has partial history.
    pub last_known_history: Vec<Message>,
    /// Number of messages the session's rig log held when the turn's writing
    /// attempt started. Its only role is the skip guard: a log whose length
    /// moved since the attempt started is left alone. The turn's own compaction
    /// splice restarts the count at the spliced length, so the guard never
    /// mistakes the turn's own write for a foreign one.
    pub pre_turn_message_count: usize,
    /// Where the prompt the turn dispatched sits in the history the turn
    /// reports, as the run recorded it when it started. Recovery starts the
    /// turn's delta there. `None` when no run dispatched a prompt.
    pub(crate) prompt_anchor: Option<PromptAnchor>,
    /// Every tool call the turn dispatched and the result each call settled
    /// with, in dispatch order. Populated from `HookChain::turn_tools()` after
    /// the turn completes. A stop drops the in-flight batch from rig's history,
    /// so this is the only record of those calls.
    pub tool_records: Vec<TurnToolRecord>,
    /// The calls the model committed this turn, in commit order, as the
    /// stream's `ToolCall` projection carried them. A stop can leave a
    /// batch's siblings undispatched, so this is the only trace of the calls
    /// the turn never ran.
    pub streamed_tool_calls: Vec<ToolCall>,
}

/// Execute a conversation turn using the agent loop with hooks.
///
/// This handles a single conversation turn: sends user input through the agent,
/// which manages tool calls and LLM interactions internally. The `HookChain<P>`
/// intercepts events (tool calls, LLM calls) and forwards them to the shared
/// `Bus`. Cancellation is delivered via `bus.cancel()`, so no per-turn UI
/// channel or drain loop is needed; the future completes when the agent
/// finishes.
///
/// # Returns
///
/// `TurnResult` with the final text and usage.
///
/// # Errors
///
/// Returns `TurnError` if:
/// - The agent completion fails (LLM error, network, etc.)
/// - User cancels via UI
pub(crate) async fn execute_turn<P, M>(
    ctx: TurnContext<'_, M>,
    permission_resolver: P,
) -> Result<TurnResult, (TurnError, Box<error::TurnContext>)>
where
    P: AsyncPermissionResolver,
    M: TurnMemory,
{
    log::info!("execute_turn: starting turn");

    // The turn's submission instant: the settle path records it beside the
    // instant the turn settled.
    let submitted_millis = crate::session::settle::now_millis();

    // The completion record the dispatch handed this turn, when it handed one.
    // The settle writes it as the turn's `a2a_tasks` fact, so a reload joins
    // the row to the record instead of replaying the turn's stored text.
    let a2a_task = ctx.a2a_task.clone();

    // The rig-memory store and log this turn keeps its conversation in. A
    // session-less turn persists nothing, so it gets no memory.
    let rig_memory = if ctx.conversation.has_session {
        match ctx
            .conversation
            .memory
            .rig_store(&ctx.conversation.conversation_id)
            .await
        {
            Ok(store) => Some((store, ctx.conversation.conversation_id.clone())),
            Err(error) => match error.refusal_text() {
                // The store refused the database: its migrations cannot carry
                // it. The turn could write nothing through it, so it fails on
                // the refusal instead of running memory-less and reporting
                // success.
                Some(refusal) => {
                    log::error!("Session store refused the turn: {refusal}");
                    return Err((TurnError::StoreRefused { msg: refusal }, unstarted()));
                }
                None => {
                    log::warn!("Failed to open the session store: {error}");
                    None
                }
            },
        }
    } else {
        None
    };

    // The conversation the run starts from: the same store the run loads, so
    // the count is exact. Recovery anchors the turn's delta on the prompt, so
    // the count's only role is the skip guard: a log whose length moved since
    // the writing attempt started is left alone. A splice the turn makes
    // restarts the count at the length its own write leaves. The keys are what
    // the settle path subtracts from the saved log to name the entries this turn
    // persisted; `None` when this read failed, so the settle can skip instead of
    // counting the session's whole history as this turn's.
    let (pre_turn_messages, pre_turn_keys): (Vec<Message>, Option<Vec<agnt_storage::MessageKey>>) =
        match &rig_memory {
            Some((store, log)) => {
                let loaded = crate::session::blocking::on_pool({
                    let store = Arc::clone(store);
                    let log = log.clone();
                    move || rig_memory::load(&*store, &log)
                })
                .await;
                match loaded {
                    Ok(Ok(conversation)) => (
                        conversation
                            .messages()
                            .iter()
                            .map(|message| (**message).clone())
                            .collect(),
                        Some(crate::session::settle::entry_keys(conversation.entries())),
                    ),
                    Ok(Err(error)) => {
                        log::warn!("Failed to load the session's pre-turn messages: {error}");
                        (vec![], None)
                    }
                    Err(error) => {
                        log::warn!("Failed to load the session's pre-turn messages: {error}");
                        (vec![], None)
                    }
                }
            }
            None => (vec![], Some(Vec::new())),
        };
    let pre_turn_message_count = pre_turn_messages.len();
    // The length the writing attempt starts from, shared with the run: the
    // between-runs splice restarts it, and the report built after a failed run
    // reads it there.
    let attempt_start = AttemptStart::new(pre_turn_message_count);

    // The fact tables the settle writes: the same database the session's rig
    // log lives in. A session-less turn records no facts, so it opens none.
    let facts = if ctx.conversation.has_session {
        match ctx.conversation.memory.facts().await {
            Ok(facts) => Some(facts),
            Err(error) => match error.refusal_text() {
                // The same refusal: the settle of a store that cannot be written
                // records nothing, so the turn runs and the refusal is an error
                // line rather than the warn of a degraded open.
                Some(refusal) => {
                    log::error!("The session's fact tables are closed to this turn: {refusal}");
                    None
                }
                None => {
                    log::warn!("Failed to open the session's fact tables: {error}");
                    None
                }
            },
        }
    } else {
        None
    };

    // Build the hook using HookChain<P> — no HookDriver needed.
    // Cancellation is driven through the shared bus's cancel channel.
    let bus = ctx.tool_infra.bus.clone();
    // Read the turn's model once: the hook prices with it and the agent is
    // built from it, so a switch landing mid-turn cannot split the two.
    let dyn_model = ctx.conversation.lock_dyn_model().clone();

    let hook = HookChain::new(
        HookEnv {
            bus: bus.clone(),
            cwd: ctx.tool_infra.cwd.clone(),
        },
        permission_resolver,
        ctx.tool_infra.closure_registry.clone(),
        ctx.tool_infra.mcp_registry.clone(),
        ctx.config.max_tool_calls_per_subturn,
        HookState {
            circuit_breaker: ctx.tool_infra.circuit_breaker.clone(),
            doom_state: ctx.tool_infra.doom_state.clone(),
            output_repetition: ctx.tool_infra.output_repetition.clone(),
            repetition_guard: ctx.tool_infra.repetition_guard,
            // `none` on the model spec selects reasoning off: the chain then
            // publishes no reasoning record for this turn at all.
            reasoning_enabled: !matches!(
                ctx.config.reasoning,
                Some(rig::completion::Reasoning::Off)
            ),
            memory: ctx.conversation.memory.memory(),
            conversation_id: ctx.conversation.conversation_id.clone(),
            compaction: ctx.conversation.compaction.clone(),
            model: dyn_model.clone(),
            meter: ctx.tool_infra.meter.clone(),
            turn_usage: ctx.tool_infra.turn_usage.clone(),
            session_usage: ctx.tool_infra.session_usage.clone(),
            store_latch: ctx.tool_infra.store_latch.clone(),
            pending_summary: ctx.tool_infra.pending_summary.clone(),
        },
    );

    // Clone the Arc BEFORE hook moves into config so we can read history after a
    // ProviderError (when rig does not provide chat_history in TurnError::messages).
    let last_known_history_arc = hook.last_known_history();
    // The cell naming the call now streaming, read after the turn so the tail
    // delta a call that streamed none owes carries that call's id.
    let inference_cell = hook.current_inference();
    // Clone the tool-log Arc for the same reason: the hook moves into the agent
    // builder, and a stop drops the in-flight batch from rig's history, so the
    // records are the only trace of those calls after the turn.
    let turn_tools_arc = hook.turn_tools();
    // Where the run puts the prompt it dispatches in the history it reports:
    // stamped when the run starts, read after the turn so recovery anchors the
    // delta on the prompt the turn actually sent.
    let dispatched_prompt = hook.dispatched_prompt();

    // Build the prompt message: the turn-scoped parts ride the message, so the
    // system block carries the session's fixed material only.
    let user_message = compose_user_message(&ctx.input);

    // Clone preamble for the 'static future
    let preamble_owned = ctx.input.preamble.map(|s| s.to_string());

    // Build and execute agent with hook
    let config = AgentPromptConfig {
        hook,
        dyn_model,
        preamble: preamble_owned,
        prompt: user_message,
        rig_memory,
        tool_server_handle: ctx.tool_infra.tool_server_handle,
        visible_tool_definitions: ctx.tool_infra.visible_tool_definitions,
        max_turns: ctx.input.max_turns,
        bus: bus.clone(),
        additional_params: ctx.config.additional_params.clone(),
        temperature: ctx.config.temperature,
        max_tokens: ctx
            .config
            .max_tokens
            .or(ctx.config.max_output_tokens)
            .map(|t| t as u64),
        reasoning: ctx.config.reasoning,
        reasoning_delivery: ReasoningDelivery::of(
            ctx.config
                .provider_kind
                .as_deref()
                .unwrap_or(&ctx.config.provider),
        ),
        model: format!("{}/{}", ctx.config.provider, ctx.config.model),
        agent: ctx.conversation.agent.clone(),
        submitted_millis,
        facts,
        pre_turn_keys,
        attempt_start: attempt_start.clone(),
        a2a_task,
        cancel_grace: ctx.cancel_grace,
    };

    let prompt_future = Box::pin(build_agent_and_stream(config));

    // Publish a context-window warning on the warning bus channel. Warnings are
    // read from the bus directly by the TUI render loop and the TTY stderr
    // subscriber.
    if let Some(limit) = ctx.config.model_context_tokens {
        let estimated = token_estimate::estimate_token_count(&pre_turn_messages);
        let threshold = (limit as f32
            * ctx
                .config
                .context_warning_threshold
                .unwrap_or(defaults::CONTEXT_WARNING_THRESHOLD)) as usize;
        log::debug!("execute_turn: token_estimate={estimated} threshold={threshold} limit={limit}");
        if estimated >= threshold {
            let _ = bus.narration().publish(NarrationEvent::SystemMessage {
                kind: NoticeKind::Warning,
                text: format!(
                    "Conversation is using ~{estimated} estimated tokens \
                     (~{}% of the {limit}-token context window). \
                     Consider running 'agent session compact' before the next turn.",
                    (estimated * 100) / limit,
                ),
            });
        }
    }

    // Spawn the completion on the current task.
    // Cancellation note: publishing CancelEvent on the bus fires Terminate on the next
    // hook entry (on_completion_call, on_text_delta, or on_dispatch), causing rig to
    // yield Cancelled { chat_history }. If the HTTP request hangs before any hook
    // fires (e.g. dead network), the stream blocks until the provider's own HTTP client
    // timeout. Ensure timeouts are configured on the client.
    let prompt_handle = tokio::spawn(prompt_future);

    // Await the completion. Cancellation is delivered via `bus.cancel()`: the
    // hook and tool proxies subscribe to that channel and fire `Terminate` /
    // return a `Cancelled` error, so no per-turn UI channel or drain loop is
    // needed here.
    log::info!("execute_turn: awaiting agent completion");

    // Collect the result from the spawned task
    let joined = prompt_handle.await;
    // The turn-end sweep: the summary slot is per turn, so nothing it stashed
    // outlives this one — a cancelled turn leaves no plan for the next turn's
    // first completion to answer.
    ctx.tool_infra.pending_summary.clear();
    let join_result = joined.map_err(|e| {
        log::error!("Agent task panicked: {e}");
        let err = TurnError::CompletionFailed {
            msg: format!("Agent task panicked: {e}"),
            kind: executor::CompletionErrorKind::Unknown,
            retry_after: None,
            exhaustion: None,
        };
        let ctx = Box::new(error::TurnContext {
            last_known_history: lock_last_known_history(&last_known_history_arc).clone(),
            pre_turn_message_count: attempt_start.count(),
            prompt_anchor: dispatched_prompt.anchor(),
            tool_records: turn_tools_arc.records(),
        });
        (err, ctx)
    })?;

    let response = join_result.map_err(|err| {
        let ctx = Box::new(error::TurnContext {
            last_known_history: lock_last_known_history(&last_known_history_arc).clone(),
            pre_turn_message_count: attempt_start.count(),
            prompt_anchor: dispatched_prompt.anchor(),
            tool_records: turn_tools_arc.records(),
        });
        (err, ctx)
    })?;

    log::info!(
        "execute_turn: complete, tool_calls={} deltas_emitted={}",
        response.tool_call_count,
        response.deltas_emitted,
    );

    Ok(TurnResult {
        text: response.text,
        usage: response.usage,
        messages: response.messages,
        tool_call_count: response.tool_call_count,
        deltas_emitted: response.deltas_emitted,
        cancelled: response.cancelled,
        cancel_reason: response.cancel_reason,
        stop_cause: response.stop_cause,
        last_inference: inference_cell.streaming(),
        last_total_tokens: response.last_total_tokens,
        last_known_history: lock_last_known_history(&last_known_history_arc).clone(),
        pre_turn_message_count: attempt_start.count(),
        prompt_anchor: dispatched_prompt.anchor(),
        tool_records: turn_tools_arc.records(),
        streamed_tool_calls: response.streamed_tool_calls,
    })
}
// region:    --- Support

/// The context of a turn that failed before its run: nothing ran, so the
/// recovery fields are empty.
fn unstarted() -> Box<error::TurnContext> {
    Box::new(error::TurnContext {
        last_known_history: vec![],
        pre_turn_message_count: 0,
        prompt_anchor: None,
        tool_records: vec![],
    })
}

/// The turn's user message: the augmentation's text part leads when the
/// session's prompt filters composed one, the prompt part follows, and the
/// turn's context part sits last.
///
/// Both turn-scoped parts ride the message, so the system block's bytes hold
/// from turn to turn; the prompt stays the message's own question.
fn compose_user_message(input: &TurnInput<'_>) -> Message {
    let mut content = Vec::with_capacity(3);
    if let Some(augmentation) = input.augmentation {
        content.push(UserContent::Text(Text::new(augmentation)));
    }
    content.push(UserContent::Text(Text::new(input.prompt.clone())));
    if let Some(context) = input.context {
        content.push(UserContent::Text(Text::new(context)));
    }
    Message::User { content }
}

/// The turn's last known history, recovered if a writer panicked mid-update.
fn lock_last_known_history(history: &Arc<Mutex<Vec<Message>>>) -> MutexGuard<'_, Vec<Message>> {
    history.lock().unwrap_or_else(PoisonError::into_inner)
}

// endregion: --- Support

// region:    --- Tests

#[cfg(test)]
#[path = "../../../../test/conversation/turn/execute.rs"]
mod execute_test;

// endregion: --- Tests
