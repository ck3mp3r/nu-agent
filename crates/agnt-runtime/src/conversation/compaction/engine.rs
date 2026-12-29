//! The one model call every compaction path makes: stream a request, report its
//! deltas, and validate the answer as compaction text.
//!
//! Two paths run a call — the manual compactor and the side-call the threshold
//! decision asks for — so the streaming loop and its rejections live here once.

use futures::StreamExt;

use agnt_kernel::bus::{LifecycleEvent, NarrationEvent};
use agnt_kernel::{CompactionRecord, CompactionSource, SessionRecord, SummaryStage};

use rig::DynModel;
use rig::completion::CompletionRequest;
use rig::operation::Completion;

use crate::bus::{CancelRx, CancelTx, LifecycleTx, NarrationTx, Stream};
use crate::conversation::turn::error::classify_report;
use crate::session::MemoryError;

// region:    --- Types

/// The channels a compaction call publishes on, taken one by one: a component
/// takes the channels it needs, never the whole hub.
#[derive(Clone, Copy)]
pub(super) struct Wires<'a> {
    pub stream: &'a Stream,
    pub narration: &'a NarrationTx,
    pub lifecycle: &'a LifecycleTx,
    pub cancel: &'a CancelTx,
}

/// One attempt at the summary call that did not answer text.
struct Failure {
    /// What the attempt failed on, as the `Failed` record words it.
    message: String,
    /// Whether the provider failed transiently, so opening the call again may
    /// answer it.
    transient: bool,
}

impl Failure {
    /// A failure a second attempt cannot clear.
    fn terminal(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            transient: false,
        }
    }

    /// A provider failure, transient when the provider's error says so.
    fn provider(error: &rig::error::ProviderError) -> Self {
        Self {
            message: format!("Compaction stream error: {error}"),
            transient: is_transient(error),
        }
    }
}

// endregion: --- Types

// region:    --- Functions

/// Stream `request` to `model` and return its validated text.
///
/// `stage` names the pass the request belongs to, and every delta this call
/// streams carries it: a split turn runs two passes into one block, and the
/// records say which pass painted which text.
///
/// A provider failure the executor's own classification calls transient — a
/// dropped stream, a rate limit, an overloaded or failing server — is tried
/// once more before the call counts as failed: one dropped connection must not
/// cost the session its compaction. A cancellation and a rejection the provider
/// answered deterministically (auth, quota, a request too long) are not tried
/// again, and neither is a folded answer that is no compaction text.
///
/// Every failure publishes one `CompactionRecord::Failed` and returns the
/// error; the failed attempt of a retry publishes nothing.
pub(super) async fn stream_text(
    wires: Wires<'_>,
    model: &DynModel<Completion>,
    request: CompletionRequest,
    source: CompactionSource,
    stage: SummaryStage,
) -> Result<String, MemoryError> {
    // One subscription for the whole call: a cancel that lands while a failed
    // attempt unwinds still ends the call, instead of starting a second one.
    let mut cancel_rx = wires.cancel.subscribe();
    let mut retried = false;
    loop {
        let attempt = stream_attempt(wires, model, request.clone(), source, stage, &mut cancel_rx);
        match attempt.await {
            Ok(text) => return Ok(text),
            Err(failure) if failure.transient && !retried => {
                if cancel_rx.try_recv().is_ok() {
                    let cancelled = Failure::terminal("Compaction cancelled by user");
                    emit_failed(wires, source, &cancelled.message).await;
                    return Err(MemoryError::backend(cancelled.message));
                }
                retried = true;
                log::warn!(
                    "Compaction summary call failed ({}); opening it once more",
                    failure.message
                );
            }
            Err(failure) => {
                emit_failed(wires, source, &failure.message).await;
                return Err(MemoryError::backend(failure.message));
            }
        }
    }
}

/// One attempt at the summary call: open the stream, read it to its end, and
/// validate the folded answer.
///
/// Nothing is published as `Failed` here, so the call publishes one record for
/// all its attempts; the deltas an attempt streamed have already gone out on the
/// text lane.
async fn stream_attempt(
    wires: Wires<'_>,
    model: &DynModel<Completion>,
    request: CompletionRequest,
    source: CompactionSource,
    stage: SummaryStage,
    cancel_rx: &mut CancelRx,
) -> Result<String, Failure> {
    // `DynModel::stream` opens the reply synchronously; a failure to open
    // (transport, auth, malformed request) surfaces here rather than as a
    // stream item.
    let stream = model.stream(request).map_err(|e| Failure::provider(&e))?;

    let mut stream = std::pin::pin!(stream);
    let mut aggregated = String::new();

    loop {
        tokio::select! {
            item = stream.next() => {
                match item {
                    Some(Ok(chunk)) => match chunk {
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Text {
                            text,
                            ..
                        }) => {
                            aggregated.push_str(&text);
                            // The summary's deltas ride the text lane: they are
                            // per-delta text, not a discrete event, and a long
                            // summary must never displace an event record from
                            // the event ring.
                            let _ = wires.stream.publish_text(SessionRecord::Compaction(
                                CompactionRecord::SummaryChunk {
                                    source,
                                    stage,
                                    delta: text.clone(),
                                    aggregated: aggregated.clone(),
                                },
                            ));
                            let _ = wires.narration.publish(
                                NarrationEvent::CompactionSummaryChunk {
                                    source,
                                    stage,
                                    delta: text,
                                    aggregated: aggregated.clone(),
                                },
                            );
                        }
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Reasoning {
                            ..
                        }) => {
                            // Reasoning is not summary content. Log it for
                            // observability but do not append it to the summary.
                            log::debug!(
                                "Compaction stream produced reasoning chunk (not summary content): {chunk:?}"
                            );
                        }
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::Start {
                            ..
                        }) => {
                            log::trace!("Compaction stream part started: {chunk:?}");
                        }
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::End {
                            content: crate::types::AssistantContent::ToolCall(_),
                            ..
                        })
                        | rig::streaming::Item::Event(rig::streaming::StreamEvent::Arguments {
                            ..
                        }) => {
                            return Err(Failure::terminal(
                                "Unexpected tool call during compaction",
                            ));
                        }
                        rig::streaming::Item::Event(rig::streaming::StreamEvent::End {
                            ..
                        }) => {
                            // The finalized part content is not summary text.
                            // Provider usage is read from the stream after the loop.
                        }
                        rig::streaming::Item::Unknown(_) => {
                            return Err(Failure::terminal("Unexpected stream chunk: unknown"));
                        }
                    },
                    Some(Err(e)) => return Err(Failure::provider(&e)),
                    None => break,
                }
            }
            Ok(_) = cancel_rx.recv() => {
                return Err(Failure::terminal("Compaction cancelled by user"));
            }
        }
    }

    // The provider's usage arrives on the folded response, which `partial()`
    // exposes once the stream ended. rig's `summary_text` validates the folded
    // answer: an errored, truncated, tool-calling, or empty answer is refused,
    // with the reason named.
    match rig_memory::summary_text(&stream.partial(), "compaction") {
        Ok(text) => Ok(text),
        Err(e) => Err(Failure::terminal(format!(
            "Compaction produced an unusable summary: {e}"
        ))),
    }
}

/// Whether `error` is a provider failure a second attempt may clear: a dropped
/// stream, a rate limit, an overloaded or failing server.
///
/// The turn executor's own classification decides it, so a turn and a compaction
/// agree on what is transient: a rejection the provider answered deterministically
/// — auth, quota, a request too long — is not tried again.
fn is_transient(error: &rig::error::ProviderError) -> bool {
    classify_report(&error.report()).is_retryable()
}

/// Emit the compaction pipeline's `Completed` rows for `summary`.
pub(super) async fn emit_completed(wires: Wires<'_>, summary: &str, source: CompactionSource) {
    let _ = wires
        .stream
        .publish(SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(source),
            summary: summary.to_string(),
        }));
    let _ = wires
        .lifecycle
        .publish(LifecycleEvent::CompactionCompleted {
            source,
            summary: summary.to_string(),
        });
}

/// Emit the compaction pipeline's `Started` rows.
pub(super) async fn emit_started(wires: Wires<'_>, source: CompactionSource) {
    let _ = wires
        .stream
        .publish(SessionRecord::Compaction(CompactionRecord::Started {
            source,
        }));
    let _ = wires
        .lifecycle
        .publish(LifecycleEvent::CompactionStarted { source });
}

/// Emit `CompactionRecord::Failed` carrying `message`.
pub(super) async fn emit_failed(wires: Wires<'_>, source: CompactionSource, message: &str) {
    let _ = wires
        .stream
        .publish(SessionRecord::Compaction(CompactionRecord::Failed {
            source,
            message: message.to_string(),
        }));
    let _ = wires.lifecycle.publish(LifecycleEvent::CompactionFailed {
        source,
        message: message.to_string(),
    });
}

// endregion: --- Functions
