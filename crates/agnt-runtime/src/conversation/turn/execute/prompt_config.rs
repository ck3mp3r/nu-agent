//! The agent a turn builds, and the run it drives: the prompt configuration and
//! the streaming loop that answers it.

use std::sync::Arc;
use std::time::Duration;

use rig::completion::{GenerationOptions, Reasoning};
use rig::tool::DynamicTool;

use crate::bus::Bus;
use crate::conversation::compaction::supersede::Landed;
use crate::conversation::turn::TurnError;
use crate::conversation::turn::proxy::FilteredToolProxy;
use crate::conversation::turn::reasoning::ReasoningDelivery;
use crate::hook::chain::HookChain;
use crate::hook::permission_resolver::AsyncPermissionResolver;
use crate::session::rig_state::SessionStateStore;
use crate::types::{Message, ToolDefinition};

use super::DEFAULT_MAX_TURNS;
use super::attempt::AttemptStart;
use super::drain::{StreamingTurnResult, drive_stream};

/// Configuration for building and prompting an agent.
pub(super) struct AgentPromptConfig<P: AsyncPermissionResolver> {
    pub(super) hook: HookChain<P>,
    /// Erased completion model the agent is built from. Cloned out of the
    /// shared `Arc<Mutex<…>>` so a concurrent `switch_model()` only affects the
    /// next turn.
    pub(super) dyn_model: rig::DynModel<rig::operation::Completion>,
    pub(super) preamble: Option<String>,
    pub(super) prompt: Message,
    /// The rig-memory store and log this turn keeps its conversation in. rig
    /// loads the conversation before the run and saves it once the run
    /// succeeds; `None` for a session-less turn, which persists nothing.
    pub(super) rig_memory: Option<(Arc<dyn rig_memory::Store>, String)>,
    pub(super) tool_server_handle: rig::tool::server::ToolServerHandle,
    pub(super) visible_tool_definitions: Vec<ToolDefinition>,
    pub(super) max_turns: Option<u32>,
    pub(super) bus: Bus,
    pub(super) additional_params: Option<serde_json::Value>,
    pub(super) temperature: Option<f64>,
    pub(super) max_tokens: Option<u64>,
    /// The reasoning the model spec selected, `None` when it selected none and
    /// the provider's own default applies.
    pub(super) reasoning: Option<Reasoning>,
    /// How this turn's provider wire takes `reasoning`.
    pub(super) reasoning_delivery: ReasoningDelivery,
    /// The model this turn runs, `vendor/model`, saved as the session's
    /// `rig::model` state record once the run persists.
    pub(super) model: String,
    /// The persona that answered the turn, empty when none was loaded. It is
    /// recorded as the settled turn's agent.
    pub(super) agent: String,
    /// When the turn was submitted, in milliseconds since the Unix epoch.
    pub(super) submitted_millis: i64,
    /// The fact tables the turn's settle writes; `None` for a session-less
    /// turn, which records nothing.
    pub(super) facts: Option<crate::session::settle::FactStore>,
    /// rig's key of every entry the log held when the turn started, `None`
    /// when that read failed: the settle then has no "before" to subtract and
    /// records nothing rather than claim the session's history.
    pub(super) pre_turn_keys: Option<Vec<agnt_storage::MessageKey>>,
    /// The length the turn's current writing attempt started from. The
    /// between-runs splice restarts it, so recovery compares the store with the
    /// length the turn's own last write left.
    pub(super) attempt_start: AttemptStart,
    /// The A2A completion record the turn's dispatch carried, when it carried
    /// one. The settle writes it as the turn's `a2a_tasks` fact.
    pub(super) a2a_task: Option<agnt_kernel::A2aTaskRecord>,
    /// How long the stream loop keeps draining after a bus cancel signal.
    /// Production passes [`CANCEL_GRACE`]; tests pass a short bound.
    pub(super) cancel_grace: Duration,
}

/// Build an agent with a hook and execute a multi-turn streaming prompt loop.
///
/// The failure is classified where the stream's last completion call is still
/// in hand, so the typed finish reason travels with it.
pub(super) async fn build_agent_and_stream<P>(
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
        reasoning,
        reasoning_delivery,
        model,
        agent: turn_agent,
        submitted_millis,
        facts,
        pre_turn_keys,
        attempt_start,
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
        // The run carries the reasoning the model spec selected: the typed
        // option, which rig encodes per provider, or the raw copilot key.
        let mut runner = agent
            .prompt(prompt.clone())
            .max_turns(effective_max_turns as usize)
            .max_invalid_tool_call_retries(3);
        if let Some(reasoning) = reasoning {
            runner = match reasoning_delivery {
                ReasoningDelivery::TypedOptions => {
                    runner.options(GenerationOptions::default().reasoning(reasoning))
                }
                delivery @ ReasoningDelivery::AdditionalParams => {
                    match crate::config::types::reasoning_word(&reasoning) {
                        Some(word) => {
                            runner.merge_additional_params(delivery.additional_params(word))
                        }
                        None => runner,
                    }
                }
            };
        }
        let stream = runner.stream();

        let result = drive_stream(stream, bus.clone(), cancel_grace, stop_ledger.clone()).await;

        // The splice slot: pass one's run ended — answered, or refused as too
        // long — so the store holds what it wrote, and this write is what the
        // next run loads. A refused pass is when the summary matters most: the
        // turn's own request no longer fits without it. A cancelled turn gets no
        // second run, and the turn-end sweep clears the slots.
        let cancelled = match &result {
            Ok(turn) => turn.cancelled,
            Err(error) => error.is_cancelled(),
        };
        if pass == 1 && !cancelled {
            let mut spliced = false;
            if let Some(supersede) = pending.take_settled() {
                if let (Some(store), Some(log)) = (&state_store, &state_session) {
                    let landed = crate::conversation::compaction::supersede::land(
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
                    // The splice rewrote the log too: the next pass starts from
                    // the length the turn's own write left, so recovery does not
                    // read it as another writer's move.
                    if let Landed::Summary { messages, .. } = landed {
                        // The splice keeps the prompt pass one sent, and pass
                        // two sends that prompt again: the stored copy goes, so
                        // the post-compaction request carries the request once.
                        let messages =
                            match crate::conversation::compaction::supersede::drop_kept_prompt(
                                Arc::clone(store),
                                log.clone(),
                                prompt.clone(),
                            )
                            .await
                            {
                                Ok(kept) => kept,
                                Err(error) => {
                                    log::warn!("compaction splice kept the turn's prompt: {error}");
                                    messages
                                }
                            };
                        // The splice rewrote the log too: the next pass starts
                        // from the length the turn's own write left, so recovery
                        // does not read it as another writer's move.
                        attempt_start.restart_at(messages);
                    }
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
    // A pass that failed with no summary to land fails the turn; a pass two
    // answers or fails in its own right.
    let result = result?;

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
        match Arc::clone(store)
            .write_state_records(model.clone(), title.clone())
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
