//! The one model call every compaction path makes: a transient provider failure
//! is retried once, and everything else fails at once with one `Failed` row.

use crate::bus::Bus;
use crate::conversation::compaction::compactor::resolve_model_spec;
use crate::conversation::compaction::engine::{Wires, stream_text};
use crate::conversation::compaction::summary;
use crate::types::Message;
use agnt_kernel::bus::{SessionRecord, Subscription};
use agnt_kernel::{CompactionRecord, CompactionSource, SummaryStage};
use rig::catalog::ModelSpec;
use rig::completion::CompletionRequest;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};
use rig_memory::CompactionSettings;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Test Support

/// A provider failure the executor's classification calls transient: a transport
/// fault the next attempt may answer.
const TRANSIENT: &str = "connection reset by peer";

/// A provider failure no second attempt clears.
const PERMANENT: &str = "authentication_error: bad key";

/// The spec the summary request is built against.
fn test_spec() -> Result<ModelSpec> {
    resolve_model_spec("openai", "gpt-4o", Some(200_000), Some(1_024), None)
        .ok_or_else(|| "openai should resolve to a registered provider id".into())
}

/// A fitted summary request over a short slice.
fn request() -> Result<CompletionRequest> {
    Ok(summary::history_request(
        &[
            Message::user("first question"),
            Message::assistant("first answer"),
        ],
        None,
        "",
        None,
        &test_spec()?,
        CompactionSettings::default(),
    )?)
}

/// The compaction records `rx` holds now, in publication order.
fn drained(rx: &mut Subscription<SessionRecord>) -> Vec<CompactionRecord> {
    let mut records = Vec::new();
    while let Ok(record) = rx.try_recv() {
        if let SessionRecord::Compaction(record) = record {
            records.push(record);
        }
    }
    records
}

/// How many of `records` are `Failed`.
fn failed_count(records: &[CompactionRecord]) -> usize {
    records
        .iter()
        .filter(|record| matches!(record, CompactionRecord::Failed { .. }))
        .count()
}

// endregion: --- Test Support

/// IF the first attempt fails with a transient provider error, THEN the engine
/// SHALL open and consume the request one more time, without publishing a
/// `Failed` row.
#[tokio::test]
async fn test_conversation_compaction_engine_retries_a_transient_failure_once() -> Result<()> {
    // -- Setup & Fixtures: the first turn drops mid-stream, the second answers.
    let bus = Bus::default();
    let mut rx = bus.stream().subscribe();
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::Text("partial".to_string()),
            MockStreamEvent::error(TRANSIENT),
        ],
        vec![
            MockStreamEvent::Text("the summary".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);

    // -- Exec
    let text = stream_text(
        wires(&bus),
        &model.clone().erase(),
        request()?,
        CompactionSource::Auto,
        SummaryStage::History,
    )
    .await?;

    // -- Check
    assert_eq!(
        text, "the summary",
        "the second attempt's text is the summary"
    );
    assert_eq!(
        model.request_count(),
        2,
        "a transient failure opens the call one more time"
    );
    let records = drained(&mut rx);
    assert_eq!(
        failed_count(&records),
        0,
        "a call that recovered publishes no Failed row, got: {records:?}"
    );
    Ok(())
}

/// WHEN the retry also fails, THEN the engine SHALL publish exactly one `Failed`
/// record and stop after the second attempt.
#[tokio::test]
async fn test_conversation_compaction_engine_retry_failing_once_more_publishes_one_failed()
-> Result<()> {
    // -- Setup & Fixtures: two turns that both drop mid-stream.
    let bus = Bus::default();
    let mut rx = bus.stream().subscribe();
    let model = MockCompletionModel::from_stream_turns([
        vec![MockStreamEvent::error(TRANSIENT)],
        vec![MockStreamEvent::error(TRANSIENT)],
        vec![
            MockStreamEvent::Text("never sent".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);

    // -- Exec
    let result = stream_text(
        wires(&bus),
        &model.clone().erase(),
        request()?,
        CompactionSource::Auto,
        SummaryStage::History,
    )
    .await;

    // -- Check
    assert!(result.is_err(), "a call that fails twice fails");
    assert_eq!(model.request_count(), 2, "exactly one retry, never more");
    let records = drained(&mut rx);
    assert_eq!(
        failed_count(&records),
        1,
        "one Failed row for the whole call, got: {records:?}"
    );
    Ok(())
}

/// IF the provider fails deterministically, THEN the engine SHALL NOT retry: the
/// next attempt cannot clear it.
#[tokio::test]
async fn test_conversation_compaction_engine_does_not_retry_a_deterministic_failure() -> Result<()>
{
    // -- Setup & Fixtures: an auth rejection, then a turn that would answer.
    let bus = Bus::default();
    let mut rx = bus.stream().subscribe();
    let model = MockCompletionModel::from_stream_turns([
        vec![MockStreamEvent::error(PERMANENT)],
        vec![
            MockStreamEvent::Text("never sent".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);

    // -- Exec
    let result = stream_text(
        wires(&bus),
        &model.clone().erase(),
        request()?,
        CompactionSource::Auto,
        SummaryStage::History,
    )
    .await;

    // -- Check
    assert!(result.is_err(), "an auth failure fails the call");
    assert_eq!(
        model.request_count(),
        1,
        "a deterministic failure is not retried"
    );
    let records = drained(&mut rx);
    assert_eq!(
        failed_count(&records),
        1,
        "the failure publishes its one Failed row, got: {records:?}"
    );
    Ok(())
}

/// IF the folded answer fails `summary_text` validation, THEN the engine SHALL
/// NOT retry: a stream that ended cleanly answered what it will answer.
#[tokio::test]
async fn test_conversation_compaction_engine_does_not_retry_an_unusable_summary() -> Result<()> {
    // -- Setup & Fixtures: a clean stream that answered no text, then one that
    // would.
    let bus = Bus::default();
    let mut rx = bus.stream().subscribe();
    let model = MockCompletionModel::from_stream_turns([
        vec![
            MockStreamEvent::reasoning("thinking hard"),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::Text("never sent".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);

    // -- Exec
    let result = stream_text(
        wires(&bus),
        &model.clone().erase(),
        request()?,
        CompactionSource::Auto,
        SummaryStage::History,
    )
    .await;

    // -- Check
    let Err(error) = result else {
        return Err("an empty summary must be refused".into());
    };
    assert!(
        error.to_string().contains("the summary is empty"),
        "the refusal names the empty summary, got: {error}"
    );
    assert_eq!(
        model.request_count(),
        1,
        "an unusable answer is a rejection, not a transient failure"
    );
    let records = drained(&mut rx);
    assert_eq!(
        failed_count(&records),
        1,
        "the rejection publishes its one Failed row, got: {records:?}"
    );
    Ok(())
}

/// WHEN a compaction retries, THEN the `Started` record SHALL stay the single one
/// the caller published: the engine never publishes a second.
#[tokio::test]
async fn test_conversation_compaction_engine_retry_publishes_no_second_started() -> Result<()> {
    // -- Setup & Fixtures: the caller announces the compaction once, then the
    // summary call fails transiently and recovers.
    let bus = Bus::default();
    let mut rx = bus.stream().subscribe();
    let model = MockCompletionModel::from_stream_turns([
        vec![MockStreamEvent::error(TRANSIENT)],
        vec![
            MockStreamEvent::Text("the summary".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let wires = wires(&bus);
    crate::conversation::compaction::engine::emit_started(wires, CompactionSource::Auto).await;

    // -- Exec
    stream_text(
        wires,
        &model.clone().erase(),
        request()?,
        CompactionSource::Auto,
        SummaryStage::History,
    )
    .await?;

    // -- Check
    let started = drained(&mut rx)
        .iter()
        .filter(|record| matches!(record, CompactionRecord::Started { .. }))
        .count();
    assert_eq!(started, 1, "one Started row for the whole compaction");
    Ok(())
}

// region:    --- Test Support

/// The engine's channels off `bus`.
fn wires(bus: &Bus) -> Wires<'_> {
    Wires {
        stream: bus.stream(),
        narration: bus.narration(),
        lifecycle: bus.lifecycle(),
        cancel: bus.cancel(),
    }
}

// endregion: --- Test Support
