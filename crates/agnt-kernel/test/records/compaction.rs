//! Compaction narration contracts: the summary sweep bracket and its failure.

use crate::bus::Stream;
use crate::records::{CompactionRecord, CompactionSource, SessionRecord, SummaryStage, TurnRecord};

use crate::test_support::Result;

/// A compaction that runs brackets its summary stream: requested, started,
/// chunks with monotonic aggregation, completed with the summary content — and
/// the turn still closes.
#[tokio::test]
async fn test_records_compaction_brackets_summary_stream() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let mut rx = stream.subscribe();
    let mut text_rx = stream.subscribe_text();

    // -- Exec
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Requested {
            source: CompactionSource::Auto,
        }))
        .map_err(|e| format!("publish requested: {e:?}"))?;
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Started {
            source: CompactionSource::Auto,
        }))
        .map_err(|e| format!("publish started: {e:?}"))?;
    stream
        .publish_text(SessionRecord::Compaction(CompactionRecord::SummaryChunk {
            source: CompactionSource::Auto,
            stage: SummaryStage::History,
            delta: "a".to_string(),
            aggregated: "a".to_string(),
        }))
        .map_err(|e| format!("publish chunk a: {e:?}"))?;
    stream
        .publish_text(SessionRecord::Compaction(CompactionRecord::SummaryChunk {
            source: CompactionSource::Auto,
            stage: SummaryStage::History,
            delta: "b".to_string(),
            aggregated: "ab".to_string(),
        }))
        .map_err(|e| format!("publish chunk ab: {e:?}"))?;
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Completed {
            source: Some(CompactionSource::Auto),
            summary: "ab".to_string(),
        }))
        .map_err(|e| format!("publish completed: {e:?}"))?;
    stream
        .publish(SessionRecord::Turn(TurnRecord::Completed {
            duration_ms: 3,
        }))
        .map_err(|e| format!("publish turn: {e:?}"))?;
    drop(stream);

    // -- Check: the event lane brackets the sweep, in order, with no deltas
    let mut tags: Vec<&str> = Vec::new();
    let mut sources: Vec<CompactionSource> = Vec::new();
    let mut summary: Option<String> = None;
    loop {
        match rx.recv().await {
            Ok(record) => match &record {
                SessionRecord::Compaction(record) => match record {
                    CompactionRecord::Requested { source } => {
                        tags.push("compaction_requested");
                        sources.push(*source);
                    }
                    CompactionRecord::Started { source } => {
                        tags.push("compaction_started");
                        sources.push(*source);
                    }
                    CompactionRecord::SummaryChunk { .. } => {
                        return Err(format!(
                            "a per-delta summary chunk must ride the text lane, not the event lane: {record:?}"
                        )
                        .into());
                    }
                    CompactionRecord::Completed { summary: text, .. } => {
                        tags.push("compaction_completed");
                        summary = Some(text.clone());
                    }
                    CompactionRecord::Failed { .. } => tags.push("compaction_failed"),
                    CompactionRecord::Uncompacted { source } => {
                        tags.push("compaction_uncompacted");
                        sources.push(*source);
                    }
                },
                SessionRecord::Inference(_) => tags.push("inference"),
                SessionRecord::Tool(_) => tags.push("tool"),
                SessionRecord::Permission(_) => tags.push("permission"),
                SessionRecord::Prompt(_) => tags.push("prompt"),
                SessionRecord::Notice(_) => tags.push("notice"),
                SessionRecord::Session(_) => tags.push("session"),
                SessionRecord::Turn(TurnRecord::Completed { .. }) => tags.push("turn"),
                SessionRecord::A2aTask(_) => tags.push("a2a_task"),
            },
            Err(crate::bus::ReceiveError::Closed) => break,
            Err(crate::bus::ReceiveError::Lagged(_)) => {
                panic!("under capacity, lag is a contract violation")
            }
        }
    }
    assert_eq!(
        tags,
        [
            "compaction_requested",
            "compaction_started",
            "compaction_completed",
            "turn"
        ],
        "a compaction brackets its summary stream and the turn still closes"
    );
    assert!(
        sources
            .iter()
            .all(|source| *source == CompactionSource::Auto),
        "the compaction source is an enumerated producer fact"
    );

    // -- Check: the summary deltas ride the text lane, aggregating monotonically
    let mut aggregates: Vec<String> = Vec::new();
    loop {
        match text_rx.recv().await {
            Ok(SessionRecord::Compaction(CompactionRecord::SummaryChunk {
                source,
                aggregated,
                ..
            })) => {
                assert_eq!(source, CompactionSource::Auto);
                aggregates.push(aggregated);
            }
            Ok(other) => {
                return Err(
                    format!("the text lane carries summary chunks alone, not {other:?}").into(),
                );
            }
            Err(crate::bus::ReceiveError::Closed) => break,
            Err(crate::bus::ReceiveError::Lagged(_)) => {
                panic!("under capacity, lag is a contract violation")
            }
        }
    }
    for window in aggregates.windows(2) {
        assert!(
            window[1].len() >= window[0].len(),
            "aggregated must accumulate monotonically"
        );
    }
    assert_eq!(
        aggregates.last().map(String::as_str),
        Some("ab"),
        "the final aggregate must be the whole summary"
    );
    assert_eq!(
        summary.as_deref(),
        Some("ab"),
        "the completed record carries the summary content"
    );
    Ok(())
}

/// The undo row is terminal on its own: it opens no bracket, and its source is
/// the enumerated producer fact, never text.
#[tokio::test]
async fn test_records_uncompacted_is_a_terminal_row() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let mut rx = stream.subscribe();

    // -- Exec
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Uncompacted {
            source: CompactionSource::Manual,
        }))
        .map_err(|e| format!("publish uncompacted: {e:?}"))?;
    drop(stream);

    // -- Check
    let record = rx.recv().await?;
    let SessionRecord::Compaction(CompactionRecord::Uncompacted { source }) = record else {
        panic!("the undo row must be Uncompacted, got: {record:?}");
    };
    assert_eq!(source, CompactionSource::Manual);
    assert!(
        matches!(rx.recv().await, Err(crate::bus::ReceiveError::Closed)),
        "the undo row is the whole sequence: nothing follows it"
    );
    Ok(())
}

/// A failed sweep narrates `Failed` instead of `Completed` and the region stays
/// untouched — the failure message is content.
#[tokio::test]
async fn test_records_compaction_failure_narrates_failed_not_completed() -> Result<()> {
    // -- Setup & Fixtures
    let stream = Stream::new();
    let mut rx = stream.subscribe();

    // -- Exec
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Requested {
            source: CompactionSource::Manual,
        }))
        .map_err(|e| format!("publish requested: {e:?}"))?;
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Started {
            source: CompactionSource::Manual,
        }))
        .map_err(|e| format!("publish started: {e:?}"))?;
    stream
        .publish(SessionRecord::Compaction(CompactionRecord::Failed {
            source: CompactionSource::Manual,
            message: "summary model unavailable".to_string(),
        }))
        .map_err(|e| format!("publish failed: {e:?}"))?;
    stream
        .publish(SessionRecord::Turn(TurnRecord::Completed {
            duration_ms: 4,
        }))
        .map_err(|e| format!("publish turn: {e:?}"))?;
    drop(stream);

    // -- Check
    let mut tags: Vec<&str> = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    loop {
        match rx.recv().await {
            Ok(record) => match &record {
                SessionRecord::Compaction(CompactionRecord::Requested { .. }) => {
                    tags.push("compaction_requested")
                }
                SessionRecord::Compaction(CompactionRecord::Started { .. }) => {
                    tags.push("compaction_started")
                }
                SessionRecord::Compaction(CompactionRecord::Failed { message, .. }) => {
                    tags.push("compaction_failed");
                    failures.push(message.clone());
                }
                SessionRecord::Compaction(_) => tags.push("compaction_other"),
                SessionRecord::Inference(_) => tags.push("inference"),
                SessionRecord::Tool(_) => tags.push("tool"),
                SessionRecord::Permission(_) => tags.push("permission"),
                SessionRecord::Prompt(_) => tags.push("prompt"),
                SessionRecord::Notice(_) => tags.push("notice"),
                SessionRecord::Session(_) => tags.push("session"),
                SessionRecord::Turn(TurnRecord::Completed { .. }) => tags.push("turn"),
                SessionRecord::A2aTask(_) => tags.push("a2a_task"),
            },
            Err(crate::bus::ReceiveError::Closed) => break,
            Err(crate::bus::ReceiveError::Lagged(_)) => {
                panic!("under capacity, lag is a contract violation")
            }
        }
    }
    assert_eq!(
        tags,
        [
            "compaction_requested",
            "compaction_started",
            "compaction_failed",
            "turn"
        ],
        "a failed sweep narrates failure, never completion"
    );
    assert_eq!(
        failures,
        ["summary model unavailable"],
        "the failure message is content"
    );
    Ok(())
}
