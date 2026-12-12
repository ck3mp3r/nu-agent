//! The turn's stream drain: rig's stream to the turn's terminal state.

use std::time::Duration;

use agnt_kernel::StopCause;
use agnt_kernel::bus::NarrationEvent;
use futures::StreamExt;
use rig::completion::request::Usage;

use crate::bus::Bus;
use crate::conversation::turn::TurnError;
use crate::hook::agent_hook::StopLedger;
use crate::types::{Message, ToolCall};

/// Result from streaming agent execution
pub(super) struct StreamingTurnResult {
    pub(super) text: String,
    pub(super) usage: Usage,
    pub(super) messages: Option<Vec<Message>>,
    /// Whether the stream was cancelled via the bus cancel channel.
    pub(super) cancelled: bool,
    /// The cancellation reason when the stream was cancelled by a hook stop
    /// (e.g. doom-loop stop). `None` for bus-cancel and normal completion.
    pub(super) cancel_reason: Option<String>,
    /// Why a guard or the user stopped the run, as the hook that stopped it
    /// recorded it. `None` when no hook stopped the run.
    pub(super) stop_cause: Option<StopCause>,
    /// Number of complete tool calls seen in the stream
    pub(super) tool_call_count: usize,
    /// The calls the model committed this turn, in commit order, as the
    /// stream's `ToolCall` projection carried them.
    pub(super) streamed_tool_calls: Vec<ToolCall>,
    /// Whether any text deltas were emitted (i.e. streaming was active)
    pub(super) deltas_emitted: bool,
    /// Total tokens from the most recent CompletionCall event
    pub(super) last_total_tokens: u64,
    /// Number of messages the session's rig log held when the turn started.
    pub(super) pre_turn_message_count: usize,
}

/// Drive the agent's stream to its terminal state.
///
/// `cancel_grace` bounds how long the loop keeps draining after the bus cancel
/// signal: rig answers the in-flight tool batch into the run before it cancels,
/// so the drain is what keeps the settled tool results in the `Cancelled`
/// history. A stream that ends on its own inside the window ran to completion,
/// so the turn reports `cancelled = false`.
pub(super) async fn drive_stream<S>(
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
                        // REASONING fragment — the hook's `on_reasoning_delta`
                        // publishes it on both lanes; the drain needs no copy.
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
