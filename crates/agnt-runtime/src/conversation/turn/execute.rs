//! Conversation turn execution using agent hooks.
//!
//! This module provides `execute_turn` which handles a single conversation turn:
//! sending user input to the LLM, executing tool calls via hooks, and returning
//! the final response. Permission and lifecycle events flow to consumers through
//! the shared `Bus`; core never threads a render handle through the turn.

use futures::StreamExt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use agnt_kernel::{InferenceId, StopCause};

use crate::bus::Bus;
use crate::config::defaults;
use crate::hook::agent_hook::{HookState, StopLedger};
use crate::hook::chain::{HookChain, HookEnv};
use crate::hook::permission_resolver::AsyncPermissionResolver;
use crate::hook::prompt_anchor::PromptAnchor;
use crate::hook::turn_tools::TurnToolRecord;
use crate::types::{Message, Text, ToolCall, ToolDefinition, UserContent};
use agnt_kernel::NoticeKind;
use agnt_kernel::bus::NarrationEvent;
use rig::tool::DynamicTool;

use super::context::{TurnContext, TurnInput};
use super::error;
use super::error::TurnError;
use super::executor;
use super::proxy::FilteredToolProxy;
use super::store::TurnMemory;
use crate::conversation::turn::token_estimate;

/// Default max tool turns when config doesn't specify a limit.
/// Matches v1 "unlimited" semantics with a practical upper bound.
const DEFAULT_MAX_TURNS: u32 = 256;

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
    /// Number of messages the session's rig log held when the turn started.
    /// Its only role is the skip guard: a log whose length moved since the turn
    /// started is left alone.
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
    // the turn started is left alone. The keys are what the settle path
    // subtracts from the saved log to name the entries this turn persisted;
    // `None` when this read failed, so the settle can skip instead of counting
    // the session's whole history as this turn's.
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
            memory: ctx.conversation.memory.memory(),
            conversation_id: ctx.conversation.conversation_id.clone(),
            compaction: ctx.conversation.compaction.clone(),
            model: dyn_model.clone(),
            meter: ctx.tool_infra.meter.clone(),
            turn_usage: ctx.tool_infra.turn_usage.clone(),
            session_usage: ctx.tool_infra.session_usage.clone(),
            store_latch: Arc::clone(&ctx.tool_infra.store_latch),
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
        model: format!("{}/{}", ctx.config.provider, ctx.config.model),
        agent: ctx.conversation.agent.clone(),
        submitted_millis,
        facts,
        pre_turn_keys,
        pre_turn_message_count,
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
            pre_turn_message_count,
            prompt_anchor: dispatched_prompt.anchor(),
            tool_records: turn_tools_arc.records(),
        });
        (err, ctx)
    })?;

    let response = join_result.map_err(|err| {
        let ctx = Box::new(error::TurnContext {
            last_known_history: lock_last_known_history(&last_known_history_arc).clone(),
            pre_turn_message_count,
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
        pre_turn_message_count: response.pre_turn_message_count,
        prompt_anchor: dispatched_prompt.anchor(),
        tool_records: turn_tools_arc.records(),
        streamed_tool_calls: response.streamed_tool_calls,
    })
}

/// Configuration for building and prompting an agent.
struct AgentPromptConfig<P: AsyncPermissionResolver> {
    hook: HookChain<P>,
    /// Erased completion model the agent is built from. Cloned out of the
    /// shared `Arc<Mutex<…>>` so a concurrent `switch_model()` only affects the
    /// next turn.
    dyn_model: rig::DynModel<rig::operation::Completion>,
    preamble: Option<String>,
    prompt: Message,
    /// The rig-memory store and log this turn keeps its conversation in. rig
    /// loads the conversation before the run and saves it once the run
    /// succeeds; `None` for a session-less turn, which persists nothing.
    rig_memory: Option<(Arc<dyn rig_memory::Store>, String)>,
    tool_server_handle: rig::tool::server::ToolServerHandle,
    visible_tool_definitions: Vec<ToolDefinition>,
    max_turns: Option<u32>,
    bus: Bus,
    additional_params: Option<serde_json::Value>,
    temperature: Option<f64>,
    max_tokens: Option<u64>,
    /// The model this turn runs, `vendor/model`, saved as the session's
    /// `rig::model` state record once the run persists.
    model: String,
    /// The persona that answered the turn, empty when none was loaded. It is
    /// recorded as the settled turn's agent.
    agent: String,
    /// When the turn was submitted, in milliseconds since the Unix epoch.
    submitted_millis: i64,
    /// The fact tables the turn's settle writes; `None` for a session-less
    /// turn, which records nothing.
    facts: Option<crate::session::settle::FactStore>,
    /// rig's key of every entry the log held when the turn started, `None`
    /// when that read failed: the settle then has no "before" to subtract and
    /// records nothing rather than claim the session's history.
    pre_turn_keys: Option<Vec<agnt_storage::MessageKey>>,
    /// Number of messages the session's rig log held when the turn started.
    pre_turn_message_count: usize,
    /// The A2A completion record the turn's dispatch carried, when it carried
    /// one. The settle writes it as the turn's `a2a_tasks` fact.
    a2a_task: Option<agnt_kernel::A2aTaskRecord>,
    /// How long the stream loop keeps draining after a bus cancel signal.
    /// Production passes [`CANCEL_GRACE`]; tests pass a short bound.
    cancel_grace: Duration,
}

/// Result from streaming agent execution
struct StreamingTurnResult {
    text: String,
    usage: rig::completion::request::Usage,
    messages: Option<Vec<Message>>,
    /// Whether the stream was cancelled via the bus cancel channel.
    cancelled: bool,
    /// The cancellation reason when the stream was cancelled by a hook stop
    /// (e.g. doom-loop stop). `None` for bus-cancel and normal completion.
    cancel_reason: Option<String>,
    /// Why a guard or the user stopped the run, as the hook that stopped it
    /// recorded it. `None` when no hook stopped the run.
    stop_cause: Option<StopCause>,
    /// Number of complete tool calls seen in the stream
    tool_call_count: usize,
    /// The calls the model committed this turn, in commit order, as the
    /// stream's `ToolCall` projection carried them.
    streamed_tool_calls: Vec<ToolCall>,
    /// Whether any text deltas were emitted (i.e. streaming was active)
    deltas_emitted: bool,
    /// Total tokens from the most recent CompletionCall event
    last_total_tokens: u64,
    /// Number of messages the session's rig log held when the turn started.
    pre_turn_message_count: usize,
}

/// Build an agent with a hook and execute a multi-turn streaming prompt loop.
///
/// The failure is classified where the stream's last completion call is still
/// in hand, so the typed finish reason travels with it.
async fn build_agent_and_stream<P>(
    config: AgentPromptConfig<P>,
) -> Result<StreamingTurnResult, TurnError>
where
    P: AsyncPermissionResolver,
{
    let AgentPromptConfig {
        hook,
        dyn_model,
        preamble,
        prompt,
        rig_memory,
        tool_server_handle,
        visible_tool_definitions,
        max_turns,
        bus,
        additional_params,
        temperature,
        max_tokens,
        model,
        agent: turn_agent,
        submitted_millis,
        facts,
        pre_turn_keys,
        pre_turn_message_count,
        a2a_task,
        cancel_grace,
    } = config;
    // Create proxy tools that expose only the filtered definitions to the LLM
    // while delegating execution to the original shared tool server handle.
    let proxy_tools: Vec<DynamicTool> = visible_tool_definitions
        .into_iter()
        .map(|def| {
            let proxy = FilteredToolProxy {
                tool_name: def.name.clone(),
                tool_definition: def,
                handle: tool_server_handle.clone(),
                bus: bus.clone(),
            };
            proxy.into_dynamic_tool()
        })
        .collect();

    // Build the agent from the turn's model. The executor clones the current
    // model out of the shared `Arc<Mutex<…>>` before each turn, so a
    // `switch_model()` between turns takes effect on the next turn.

    // The agent keeps its conversation in the rig-memory store: rig loads it
    // before the run and saves it once the run succeeds. A session-less turn
    // gets no store, so rig neither loads nor saves a conversation.
    // The turn's tool records, read after the run: the hook writes them as each
    // call is dispatched and settles, and the settle path records their status.
    let turn_tools = hook.turn_tools();
    // Why a guard or the user stops the run: the hook records the cause, and the
    // executor reads it after the run to narrate and steer the stop.
    let stop_ledger = hook.stop_ledger();
    // The compaction slot and the meter: read between the two runs, when the
    // side-call's summary becomes the conversation's summary.
    let pending = hook.pending_summary();
    let meter = hook.meter();
    let mut builder = rig::agent::AgentBuilder::new(dyn_model)
        .add_hook(hook)
        .dynamic_tools(proxy_tools);
    // Keep the store handle for the host-written state records below: rig saves
    // the conversation at run end, and the state records and listing are ours.
    let state_store = rig_memory.as_ref().map(|(store, _)| Arc::clone(store));
    let state_session = rig_memory.as_ref().map(|(_, log)| log.clone());
    if let Some((store, log)) = rig_memory {
        builder = builder.memory(store).conversation(log);
    }
    if let Some(p) = preamble {
        builder = builder.preamble(&p);
    }
    let effective_max_turns = max_turns.unwrap_or(DEFAULT_MAX_TURNS);
    builder = builder.default_max_turns(effective_max_turns as usize);
    if let Some(params) = additional_params {
        builder = builder.additional_params(params);
    }
    if let Some(t) = temperature {
        builder = builder.temperature(t);
    }
    if let Some(m) = max_tokens {
        builder = builder.max_tokens(m);
    }
    let agent = builder.build();

    // The turn runs at most twice: when the threshold decision asked a side-call
    // for a summary, the between-runs splice lands it in the store and the second
    // run answers the turn against the summarized context. The agent is reusable:
    // a second prompt loads the conversation before its run, so it sent what the
    // splice wrote.
    let mut pass = 1u8;
    let result = loop {
        let stream = agent
            .prompt(prompt.clone())
            .max_turns(effective_max_turns as usize)
            .max_invalid_tool_call_retries(3)
            .stream();

        let result = drive_stream(
            stream,
            bus.clone(),
            cancel_grace,
            pre_turn_message_count,
            stop_ledger.clone(),
        )
        .await?;

        // The splice slot: pass one's run ended, so the store holds its exchange,
        // and this write is what the next run loads. A cancelled turn gets no
        // second run, and the turn-end sweep clears the slots.
        if pass == 1 && !result.cancelled {
            let mut spliced = false;
            if let Some(supersede) = pending.take_settled() {
                if let (Some(store), Some(log)) = (&state_store, &state_session) {
                    crate::conversation::compaction::supersede::land(
                        supersede,
                        Arc::clone(store),
                        log.clone(),
                        bus.stream(),
                        bus.lifecycle(),
                    )
                    .await;
                    // The splice rewrote the context the metered request
                    // described, so the anchor no longer describes the next
                    // request.
                    meter.reset();
                }
                spliced = true;
            }
            if spliced {
                pass = 2;
                continue;
            }
        }
        break result;
    };

    // rig saved the conversation at run end. Write the host-owned state records
    // and refresh the listing, so `SavedAgent::model()`/`title()` and the session
    // list see this turn. The same read-back names the entries the run persisted,
    // so the turn's facts are written in one transaction beside them. A
    // cancelled turn saves nothing, so it writes nothing.
    if !result.cancelled
        && let Some(store) = &state_store
    {
        let settle_records = turn_tools.records();
        let title = result
            .messages
            .as_deref()
            .and_then(crate::session::rig_state::title_of_messages);
        match crate::session::rig_state::write_state_records(
            Arc::clone(store),
            model.clone(),
            title.clone(),
        )
        .await
        {
            Ok(saved) => {
                if let (Some(facts), Some(session_id)) = (&facts, &state_session) {
                    let input = crate::session::settle::SettleInput {
                        session_id: session_id.as_str(),
                        model: &model,
                        agent: &turn_agent,
                        submitted_millis,
                        keys: crate::session::settle::new_keys(&saved, pre_turn_keys.as_deref()),
                        records: &settle_records,
                        a2a_task,
                    };
                    if let Err(error) = facts.settle(input).await {
                        log::warn!("Failed to record the settled turn's facts: {error}");
                    }
                }
            }
            Err(error) => log::warn!("Failed to write session state records: {error}"),
        }
    }

    Ok(result)
}

/// Drive the agent's stream to its terminal state.
///
/// `cancel_grace` bounds how long the loop keeps draining after the bus cancel
/// signal: rig answers the in-flight tool batch into the run before it cancels,
/// so the drain is what keeps the settled tool results in the `Cancelled`
/// history. A stream that ends on its own inside the window ran to completion,
/// so the turn reports `cancelled = false`.
async fn drive_stream<S>(
    stream: S,
    bus: Bus,
    cancel_grace: Duration,
    pre_turn_message_count: usize,
    stop_ledger: StopLedger,
) -> Result<StreamingTurnResult, TurnError>
where
    S: futures::Stream<
            Item = Result<rig::agent::MultiTurnStreamItem, rig::completion::PromptError>,
        >,
{
    tokio::pin!(stream);

    let mut text = String::new();
    let mut usage = rig::completion::request::Usage::default();
    let mut messages: Option<Vec<Message>> = None;
    let mut tool_call_count: usize = 0;
    let mut streamed_tool_calls: Vec<ToolCall> = Vec::new();
    let mut last_total_tokens: u64 = 0;
    // Why the turn's latest completion stopped, as its `CompletionCall`
    // reported it. rig surfaces that call before the failure the reply leaves
    // behind, so the typed reason is here when the failure arrives.
    let mut finish: Option<rig::completion::FinishReason> = None;
    let mut cancelled = false;
    let mut cancel_reason: Option<String> = None;
    let mut deltas_emitted = false;
    let mut cancel_rx = bus.cancel().subscribe();
    // Set when the bus cancel signal fires. From then on the loop drains the
    // stream until rig yields its canonical `Cancelled` history or this
    // deadline passes: rig answers the in-flight tool batch into the run
    // before it cancels, so the drain is what keeps the settled results.
    let mut grace_deadline: Option<tokio::time::Instant> = None;

    loop {
        let item = match grace_deadline {
            Some(deadline) => {
                tokio::select! {
                    biased;
                    item = stream.next() => item,
                    _ = tokio::time::sleep_until(deadline) => {
                        log::trace!("Cancel grace expired; dropping the stream");
                        break;
                    }
                }
            }
            None => {
                tokio::select! {
                    biased;
                    item = stream.next() => item,
                    Ok(_) = cancel_rx.recv() => {
                        log::trace!("Stream cancelled via bus cancel channel");
                        cancelled = true;
                        grace_deadline = Some(tokio::time::Instant::now() + cancel_grace);
                        continue;
                    }
                }
            }
        };
        match item {
            Some(Ok(event)) => match event {
                // --- STREAMED ASSISTANT CONTENT ---
                rig::agent::MultiTurnStreamItem::StreamAssistantItem(content) => {
                    match content {
                        // TEXT DELTA
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Text {
                            text: delta,
                            ..
                        }) => {
                            text.push_str(&delta);
                            deltas_emitted = true;
                        }
                        // TOOL CALL ARGUMENTS (complete, post-assembly)
                        // Hook's on_dispatch has already resolved. The hook already
                        // emitted ToolStarted + permission events.
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Arguments {
                            ..
                        }) => {
                            tool_call_count += 1;
                        }
                        // PART STARTED — no v0.42 equivalent, nothing to do
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Start {
                            ..
                        }) => {
                            log::trace!("Stream part started");
                        }
                        // REASONING fragment — ignore for now
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Reasoning {
                            ..
                        }) => {}
                        // PART ENDED — finalized content, not needed here
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::End {
                            ..
                        }) => {}
                        // Unknown provider-specific content — ignore
                        rig::streaming::Item::Unknown(_) => {}
                    }
                }

                // --- PER-SUBCALL USAGE ---
                rig::agent::MultiTurnStreamItem::CompletionCall(call) => {
                    last_total_tokens = call.usage.total_tokens.unwrap_or(0);
                    finish = call.finish_reason.clone();
                }

                // --- FINAL RESPONSE ---
                rig::agent::MultiTurnStreamItem::FinalResponse(fin) => {
                    text = fin.output();
                    usage = fin.usage();
                    messages = Some(fin.messages().to_vec());
                }

                // --- MODEL TURN RETRIED ---
                // rig's contract: "Text and reasoning deltas emitted for this
                // turn were provisional. A consumer should discard or visually
                // reset output associated with `turn`." Reset the accumulated
                // text and the delta flag so the retry's output overwrites
                // cleanly, and signal the TUI to discard the provisional
                // streaming block (empty reason = silent discard).
                rig::agent::MultiTurnStreamItem::ModelTurnRetried { .. } => {
                    deltas_emitted = false;
                    text.clear();
                    // The rejected attempt's finish reason describes a reply
                    // the run replaced, not the one it fails on.
                    finish = None;
                    // The provisional output is replaced, not stopped: the
                    // drawers drop what they streamed for this call and the
                    // retry starts clean. The typed variant carries that, so no
                    // drawer reads a reason to learn it.
                    let _ = bus
                        .narration()
                        .publish(NarrationEvent::InferenceOutputReset);
                }

                // --- COMMITTED TOOL CALL ---
                // The committed-call projection: history holds this call, so
                // the model emitted it this turn. Tracked for the cancel
                // path's reconciliation — a stop can leave a batch's
                // siblings undispatched, and only the stream names them.
                rig::agent::MultiTurnStreamItem::ToolCall { tool_call } => {
                    streamed_tool_calls.push(tool_call);
                    // A reply that carried a call is not an answerless cut: its
                    // calls run, and the turn goes on to another completion.
                    // The reason it stopped must not outlive the turn it names.
                    finish = None;
                }

                // --- TOOL LIFECYCLE ---
                // rig reports a call starting before its dispatch hooks run and
                // each accepted output item as it lands. The row and its result
                // are the dispatch and outcome hooks' records — publishing one
                // here would push a duplicate. A tool item also proves the reply
                // it came from ended with calls, so the turn it belongs to was
                // not an answerless cut, and the finish reason above no longer
                // describes any failure.
                rig::agent::MultiTurnStreamItem::ToolExecutionStarted { .. }
                | rig::agent::MultiTurnStreamItem::ToolResultItem { .. } => {
                    finish = None;
                }

                // MultiTurnStreamItem is #[non_exhaustive] — required wildcard arm.
                // Future rig versions may add new variants; we ignore them here.
                _ => {}
            },
            Some(Err(e)) => {
                // Check whether rig cancelled the agent loop via the hook's Terminate action.
                match e {
                    rig::completion::PromptError::Cancelled {
                        reason,
                        chat_history,
                    } => {
                        log::trace!("Stream Cancelled: history_len={}", chat_history.len());
                        messages = Some(chat_history);
                        cancelled = true;
                        cancel_reason = Some(reason);
                        break;
                    }
                    other => return Err(TurnError::from_failure(other, finish.as_ref())),
                }
            }
            None => {
                log::trace!("Stream completed normally");
                // A stream that ends on its own during the grace window ran to
                // completion: rig saved the turn, so the cancel arrived too
                // late to matter and the turn completes normally.
                if grace_deadline.is_some() && messages.is_some() {
                    cancelled = false;
                }
                break;
            }
        }
    }

    Ok(StreamingTurnResult {
        text,
        usage,
        messages,
        cancelled,
        cancel_reason,
        stop_cause: stop_ledger.take(),
        tool_call_count,
        streamed_tool_calls,
        deltas_emitted,
        last_total_tokens,
        pre_turn_message_count,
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
#[path = "../../../test/conversation/turn/execute.rs"]
mod execute_test;

// endregion: --- Tests
