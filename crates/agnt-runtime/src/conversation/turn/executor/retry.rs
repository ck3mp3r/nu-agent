//! Retry/steering loop for `TurnExecutor::execute`.
//!
//! The loop runs the turn future repeatedly, applying four independent retry
//! budgets (backoff `attempt`, `feedback_retries`, `max_turns_feedback_retries`,
//! `rep_stop_retries`) and the OutputBudget max_tokens auto-raise. It returns
//! the final `TurnResult` or the terminal `(TurnError, TurnContext)` for
//! post-loop dispatch.
//!
//! Steering rides the retry prompt: a steering message is prepended to the next
//! attempt's prompt. Every retry builds a fresh agent that loads the session
//! store, so each retry arm persists the failed attempt's delta first — the
//! next attempt then sees the work the previous attempt committed. A
//! session-less turn persists nothing and steers the same way.

use std::sync::Arc;

use agnt_kernel::StopCause;

use crate::config::{Config, defaults};
use crate::conversation::turn::feedback::{
    FeedbackPhase, build_feedback_message, build_max_turns_feedback_message, is_model_correctable,
};
use crate::conversation::turn::{TurnContext, TurnConversation, TurnInput, error, execute_turn};
use crate::hook::output_repetition::OUTPUT_REPETITION_BACKOFF_MESSAGE;
use crate::hook::permission_resolver::AsyncPermissionResolver;

use super::core::{TurnExecutor, TurnPrompt};
use super::error_kind::CompletionErrorKind;
use super::{PersistStage, TurnRecovery, TurnReport};
use crate::conversation::turn::TurnError;
use crate::conversation::turn::TurnExhaustion;
use crate::conversation::turn::TurnResult;
use agnt_kernel::NoticeKind;
use agnt_kernel::bus::NarrationEvent;

impl<'a, S> TurnExecutor<'a, S>
where
    S: crate::conversation::managers::SessionManager<
            Memory = crate::conversation::state::memory::MemoryOf,
            InnerMemory = crate::session::CachedMemory,
        >,
{
    /// Run the retry/steering loop. Returns the final `TurnResult` (Ok) or the
    /// terminal `(TurnError, TurnContext)` (Err) for post-loop dispatch.
    pub(super) async fn run_retry_loop<P: AsyncPermissionResolver>(
        &mut self,
        prompt: TurnPrompt,
        conversation_id: String,
        saved_tool_definitions: Vec<crate::types::ToolDefinition>,
        final_session_id: Option<&str>,
        permission_resolver: P,
    ) -> Result<TurnResult, (TurnError, Box<error::TurnContext>)> {
        let TurnPrompt {
            prompt,
            preamble,
            augmentation,
            context,
        } = prompt;
        let mut attempt = 0u8;
        // Per-turn feedback budget for model-correctable provider failures,
        // independent of the backoff `attempt` counter: feedback retries never
        // consume the backoff budget and vice versa.
        let mut feedback_retries = 0u8;
        // Per-turn steering budget for MaxTurnsExceeded failures, independent
        // of the backoff `attempt` and provider `feedback_retries` counters:
        // each steering retry appends one user-role message and re-runs the
        // turn with a fresh tool-call budget.
        let mut max_turns_feedback_retries = 0u8;
        // Per-turn steering budget for output-repetition guard stops:
        // converting a repetition stop into a steering retry (steering
        // message + ladder reset) re-runs the turn, up to the
        // MAX_REPETITION_STOP_RETRIES cap; a stop at the cap is terminal.
        // Independent of the other retry counters.
        let mut rep_stop_retries = 0u8;
        // Steering carrier: the steering message for the next attempt, prepended
        // to the retry prompt. The host never appends the steering as its own
        // persist act — the steering rides the prompt; a steered attempt's
        // delta/save carries it only when rig commits it into the reported
        // history.
        let mut steering: Option<String> = None;
        // Per-attempt Config override for the OutputBudget max_tokens auto-raise.
        // When set, this clone (with a raised max_tokens) is used for the next
        // attempt instead of `self.config`. Cleared implicitly by being replaced
        // each time a raise is applied; None means use the base config.
        let mut attempt_config: Option<Config> = None;
        loop {
            // Restore tool definitions on retry attempts (backoff, feedback,
            // or steering: the previous attempt consumed them via
            // std::mem::take)
            if attempt > 0
                || feedback_retries > 0
                || max_turns_feedback_retries > 0
                || rep_stop_retries > 0
            {
                self.tool_infra.visible_tool_definitions = saved_tool_definitions.clone();
            }

            // Reset doom loop state at the start of every turn attempt
            self.tool_infra.lock_doom_state().reset();
            let attempt_cfg = attempt_config.as_ref();
            let turn_ctx = TurnContext::new(
                TurnConversation {
                    memory: Arc::clone(self.memory_state.memory()),
                    conversation_id: conversation_id.clone(),
                    agent: self.agent.clone(),
                    has_session: final_session_id.is_some(),
                    dyn_model: self.dyn_model.clone(),
                    compaction: self.compaction.clone(),
                },
                TurnInput {
                    prompt: match &steering {
                        Some(message) => format!("{message}\n\n{prompt}"),
                        None => prompt.clone(),
                    },
                    preamble: preamble.as_deref(),
                    augmentation: augmentation.as_deref(),
                    context: context.as_deref(),
                    max_turns: self.config.max_tool_turns,
                },
                super::core::ToolInfra {
                    closure_registry: self.tool_infra.closure_registry.clone(),
                    mcp_registry: self.tool_infra.mcp_registry.clone(),
                    tool_server_handle: self.tool_infra.tool_server_handle.clone(),
                    visible_tool_definitions: std::mem::take(
                        &mut self.tool_infra.visible_tool_definitions,
                    ),
                    circuit_breaker: self.tool_infra.circuit_breaker.clone(),
                    doom_state: self.tool_infra.doom_state.clone(),
                    output_repetition: self.tool_infra.output_repetition.clone(),
                    repetition_guard: self.tool_infra.repetition_guard,
                    meter: self.tool_infra.meter.clone(),
                    // A retry is still the same turn: its calls accumulate into
                    // the same cells, so the turn's sums cover every attempt.
                    turn_usage: self.tool_infra.turn_usage.clone(),
                    session_usage: self.tool_infra.session_usage.clone(),
                    bus: self.tool_infra.bus.clone(),
                    cwd: self.tool_infra.cwd.clone(),
                    store_latch: Arc::clone(&self.tool_infra.store_latch),
                    pending_summary: self.tool_infra.pending_summary.clone(),
                },
                attempt_cfg.unwrap_or(self.config),
            )
            .with_a2a_task(self.a2a_task.clone());

            // Retries and the initial attempt both run the same turn future.
            let result = execute_turn(turn_ctx, permission_resolver.clone()).await;

            match &result {
                Err((
                    crate::conversation::turn::TurnError::CompletionFailed {
                        kind,
                        msg,
                        retry_after,
                        ..
                    },
                    ctx,
                )) => {
                    // Hard error path — check if retryable using the pre-classified kind
                    let has_partial_history = !ctx.last_known_history.is_empty();
                    log::debug!(
                        "Hard error: kind={kind:?} retryable={} history_len={}",
                        kind.is_retryable(),
                        ctx.last_known_history.len()
                    );
                    // Feedback retry: model-correctable provider failures get
                    // one re-run per feedback message, capped per turn by
                    // MAX_PROVIDER_FEEDBACK_RETRIES. The kinds are disjoint
                    // from the backoff branch's retryable kinds, so the two
                    // budgets never interact.
                    if is_model_correctable(kind)
                        && feedback_retries < defaults::MAX_PROVIDER_FEEDBACK_RETRIES
                        && has_partial_history
                    {
                        feedback_retries += 1;
                        // Escalating steering: the first feedback is a gentle
                        // remedy, subsequent steers escalate to a stronger
                        // remedy so the model sees different guidance on each
                        // repeated failure.
                        let phase = if feedback_retries == 1 {
                            FeedbackPhase::First
                        } else {
                            FeedbackPhase::Backoff
                        };
                        let feedback = build_feedback_message(
                            kind,
                            phase,
                            msg,
                            self.config.output_budget_empty_remedy.as_deref(),
                            self.config.output_budget_remedy_mode.as_deref(),
                        );
                        log::warn!(
                            "Model-correctable error ({kind:?}), feedback retry {feedback_retries}/{}.",
                            defaults::MAX_PROVIDER_FEEDBACK_RETRIES
                        );
                        // Opt-in max_tokens auto-raise for OutputBudget retries:
                        // compute the raised value for the NEXT attempt only and
                        // stash it in `attempt_config`. The raise applies only
                        // when enabled, the kind is OutputBudget, the effective
                        // max_tokens is set, and the base is below the cap. The
                        // base is read from the attempt's effective config (the
                        // raised value from a prior retry), so consecutive
                        // OutputBudget failures compound the raise.
                        let effective = attempt_config.as_ref().unwrap_or(self.config);
                        if *kind == CompletionErrorKind::OutputBudget
                            && self
                                .config
                                .output_budget_raise_enabled
                                .unwrap_or(defaults::OUTPUT_BUDGET_RAISE_ENABLED)
                            && let Some(base) = effective.max_tokens.or(effective.max_output_tokens)
                            && base
                                < self
                                    .config
                                    .output_budget_raise_cap
                                    .unwrap_or(defaults::OUTPUT_BUDGET_RAISE_CAP)
                        {
                            let multiplier = self
                                .config
                                .output_budget_raise_multiplier
                                .unwrap_or(defaults::OUTPUT_BUDGET_RAISE_MULTIPLIER);
                            let cap = self
                                .config
                                .output_budget_raise_cap
                                .unwrap_or(defaults::OUTPUT_BUDGET_RAISE_CAP);
                            let raised = ((base as f64 * multiplier) as u64).min(cap as u64);
                            let mut cfg = self.config.clone();
                            cfg.max_tokens = Some(raised as u32);
                            attempt_config = Some(cfg);
                            log::warn!(
                                "OutputBudget retry: raising max_tokens {base} -> {raised} (cap {cap})"
                            );
                        } else {
                            // The raise does not apply to this retry — clear any
                            // prior raised override so a later non-OutputBudget
                            // feedback retry in the same turn runs with the base
                            // config, not the inherited raised max_tokens.
                            attempt_config = None;
                        }
                        // The retry builds a fresh agent that loads the session
                        // store, so the failed attempt's delta is persisted first:
                        // the next attempt sees the work this one committed.
                        self.persist_turn_delta(
                            final_session_id,
                            &prompt,
                            TurnReport::new(&ctx.last_known_history, ctx.prompt_anchor),
                            ctx.pre_turn_message_count,
                            PersistStage::MidFlight {
                                keep_head: steering.is_some(),
                            },
                            TurnRecovery {
                                tool_records: &ctx.tool_records,
                                streamed_text: None,
                            },
                        )
                        .await;
                        steering = Some(feedback);
                        continue;
                    }
                    if kind.is_retryable()
                        && attempt < self.config.max_retries.unwrap_or(defaults::MAX_RETRIES)
                        && has_partial_history
                    {
                        attempt += 1;
                        let base_delay = self
                            .config
                            .retry_base_delay_ms
                            .unwrap_or(defaults::RETRY_BASE_DELAY_MS)
                            .saturating_mul(1u64 << attempt.min(5))
                            .min(30_000);
                        // Random jitter: ±20% (0.8–1.2× multiplier) per Goose strategy
                        let jitter_factor = 0.8 + (rand::random::<f64>() * 0.4);
                        // The wait is the one the failure's report asked for,
                        // read through rig's own hint reader at the
                        // classification boundary; the backoff is the floor
                        // when the provider asked for none.
                        let raw_delay = (*retry_after)
                            .map(|wait| wait.as_millis() as u64)
                            .unwrap_or(base_delay);
                        let delay_ms = (raw_delay as f64 * jitter_factor) as u64;
                        log::warn!(
                            "Retryable error ({kind:?}), attempt {attempt}/{}. Retrying in {delay_ms}ms.",
                            self.config.max_retries.unwrap_or(defaults::MAX_RETRIES)
                        );
                        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
                        // Persist the failed attempt's delta before the retry: the
                        // next attempt loads the session store and must see it.
                        self.persist_turn_delta(
                            final_session_id,
                            &prompt,
                            TurnReport::new(&ctx.last_known_history, ctx.prompt_anchor),
                            ctx.pre_turn_message_count,
                            PersistStage::MidFlight {
                                keep_head: steering.is_some(),
                            },
                            TurnRecovery {
                                tool_records: &ctx.tool_records,
                                streamed_text: None,
                            },
                        )
                        .await;
                        continue;
                    }
                    // Exhausted retries — record the attempt count as data. The
                    // user-facing text is composed from it at the dispatch
                    // boundary, never parsed back out of a message.
                    if attempt > 0 {
                        log::warn!("Retries exhausted after {attempt} attempts: {kind:?}");
                        break Err((
                            crate::conversation::turn::TurnError::CompletionFailed {
                                msg: msg.clone(),
                                kind: kind.clone(),
                                retry_after: *retry_after,
                                exhaustion: Some(TurnExhaustion::Retries {
                                    attempts: attempt as usize,
                                }),
                            },
                            Box::new(error::TurnContext {
                                last_known_history: ctx.last_known_history.clone(),
                                pre_turn_message_count: ctx.pre_turn_message_count,
                                prompt_anchor: ctx.prompt_anchor,
                                tool_records: ctx.tool_records.clone(),
                            }),
                        ));
                    }
                    // Steering exhausted: the model-correctable error failed
                    // after every steering retry. The partial response text is
                    // not carried in the error path, so the dispatch boundary
                    // appends the explicit no-output statement.
                    if is_model_correctable(kind)
                        && feedback_retries >= defaults::MAX_PROVIDER_FEEDBACK_RETRIES
                    {
                        log::warn!(
                            "Steering exhausted after {feedback_retries} feedback retries: {kind:?}"
                        );
                        break Err((
                            crate::conversation::turn::TurnError::CompletionFailed {
                                msg: msg.clone(),
                                kind: kind.clone(),
                                retry_after: *retry_after,
                                exhaustion: Some(TurnExhaustion::NoOutput),
                            },
                            Box::new(error::TurnContext {
                                last_known_history: ctx.last_known_history.clone(),
                                pre_turn_message_count: ctx.pre_turn_message_count,
                                prompt_anchor: ctx.prompt_anchor,
                                tool_records: ctx.tool_records.clone(),
                            }),
                        ));
                    }
                    break result;
                }
                Err((
                    crate::conversation::turn::TurnError::MaxTurnsExceeded {
                        msg,
                        messages,
                        max_turns,
                    },
                    ctx,
                )) => {
                    // Steering retry: exhaustion is a steering opportunity, not a
                    // hard stop. Prepend the model-facing steering message and
                    // re-run the turn with a fresh tool-call budget, capped per
                    // turn by MAX_TURNS_FEEDBACK_RETRIES. The exhausted attempt's
                    // delta is persisted first, so the retry's fresh agent loads
                    // the tool exchanges this attempt committed.
                    if max_turns_feedback_retries < defaults::MAX_TURNS_FEEDBACK_RETRIES {
                        max_turns_feedback_retries += 1;
                        log::warn!(
                            "Max turns exceeded, steering retry {max_turns_feedback_retries}/{}.",
                            defaults::MAX_TURNS_FEEDBACK_RETRIES
                        );
                        self.persist_turn_delta(
                            final_session_id,
                            &prompt,
                            TurnReport::new(messages, ctx.prompt_anchor),
                            ctx.pre_turn_message_count,
                            PersistStage::MidFlight {
                                keep_head: steering.is_some(),
                            },
                            TurnRecovery {
                                tool_records: &ctx.tool_records,
                                streamed_text: None,
                            },
                        )
                        .await;
                        steering = Some(build_max_turns_feedback_message(*max_turns));
                        continue;
                    }
                    let msg_preview = &msg[..msg.floor_char_boundary(200)];
                    log::error!("Turn error (path A non-cancelled): {msg_preview}");
                    let user_msg = format!("Turn failed: {msg}");
                    break Err((
                        crate::conversation::turn::TurnError::MaxTurnsExceeded {
                            msg: user_msg,
                            max_turns: *max_turns,
                            messages: messages.clone(),
                        },
                        Box::new(error::TurnContext {
                            last_known_history: ctx.last_known_history.clone(),
                            pre_turn_message_count: ctx.pre_turn_message_count,
                            prompt_anchor: ctx.prompt_anchor,
                            tool_records: ctx.tool_records.clone(),
                        }),
                    ));
                }
                Ok(turn_result)
                    if turn_result.cancelled
                        && turn_result.stop_cause == Some(StopCause::OutputRepetition) =>
                {
                    // Path C stop-to-steering: the repetition guard stopped the
                    // stream mid-turn and the Ok-cancelled result carries the
                    // reason. Below the retry cap, publish the steering notice,
                    // prepend the repetition steering message to the retry prompt,
                    // reset the escalation ladder (the retry starts fresh at
                    // First), and re-run the turn. A stop at the cap exhausts it
                    // and falls through to the terminal surface after the loop.
                    if rep_stop_retries < defaults::MAX_REPETITION_STOP_RETRIES {
                        rep_stop_retries += 1;
                        log::warn!(
                            "Repetition stop converted to steering retry {rep_stop_retries}/{}. ",
                            defaults::MAX_REPETITION_STOP_RETRIES
                        );
                        let _ = self.tool_infra.bus.narration().publish(
                            NarrationEvent::SystemMessage {
                                kind: NoticeKind::Warning,
                                text: super::core::REPETITION_STEERING_NOTICE.to_string(),
                            },
                        );
                        self.tool_infra.lock_output_repetition().reset_ladder();
                        // The stopped attempt's delta is persisted before the retry:
                        // the retry's fresh agent loads the session store and must
                        // see the work this attempt committed. The steering message
                        // is set after the persist, so the persist reports this
                        // attempt's own stage.
                        let history = turn_result
                            .messages
                            .as_deref()
                            .unwrap_or(turn_result.last_known_history.as_slice());
                        self.persist_turn_delta(
                            final_session_id,
                            &prompt,
                            TurnReport::new(history, turn_result.prompt_anchor),
                            turn_result.pre_turn_message_count,
                            PersistStage::MidFlight {
                                keep_head: steering.is_some(),
                            },
                            TurnRecovery {
                                tool_records: &turn_result.tool_records,
                                streamed_text: None,
                            },
                        )
                        .await;
                        steering = Some(OUTPUT_REPETITION_BACKOFF_MESSAGE.to_string());
                        continue;
                    }
                    break result;
                }
                _ => break result,
            }
        }
    }
}
