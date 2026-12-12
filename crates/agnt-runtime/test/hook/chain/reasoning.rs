//! The reasoning lane: the deltas a call streams and the block it settles with.
//!
//! These tests drive a real rig turn through the real `HookChain`, so they pin
//! the producer — both lanes, the shared inference id, and the `Off` gate.

use super::*;

use agnt_kernel::bus::Subscription;
use agnt_kernel::{InferenceRecord, SessionRecord};

// region:    --- Tests

/// WHEN a call streams reasoning deltas, THE chain PUBLISHES both-lane records
/// (delta, aggregated, inference id) and THEN one `ReasoningSettled` under the
/// same id carrying the block's text.
#[tokio::test]
async fn test_chain_reasoning_publishes_both_lanes_and_one_settle() -> Result<()> {
    // -- Setup & Fixtures: a call that thinks before it answers.
    let fixture = RepetitionTurnFixture::new()?;
    fixture.queue_turn(vec![vec![
        MockStreamEvent::reasoning_delta("step "),
        MockStreamEvent::reasoning_delta("two"),
        MockStreamEvent::Text("answer".to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]]);
    let mut records = fixture.bus.stream().subscribe_text();
    let mut records_settle = fixture.bus.stream().subscribe();
    let mut narrated = fixture.bus.narration().subscribe();

    // -- Exec
    let items = fixture.turn(false).await?;
    if items.iter().any(|item| item.is_err()) {
        return Err(format!("the streamed turn must complete, got {items:?}").into());
    }

    // -- Check: the deltas accumulate from the call start, on the record lane.
    let (delta_inference, chunks) = reasoning_chunks(&mut records);
    if chunks != reasoning_expected() {
        return Err(format!("the record lane must carry the deltas, got {chunks:?}").into());
    }

    // -- Check: the narration lane carries the same deltas.
    let hub = narrated_reasoning_chunks(&mut narrated);
    if hub != reasoning_expected() {
        return Err(format!("the narration lane must carry the same, got {hub:?}").into());
    }

    // -- Check: exactly one settle, under the id the deltas named, carrying the
    // measure of the call's thinking.
    let settles = settle_records(&mut records_settle);
    if settles.len() != 1 {
        return Err(
            format!("an accepted turn publishes exactly one settle, got {settles:?}").into(),
        );
    }
    let settled = &settles[0];
    if settled.thinking.as_deref() != Some("step two") {
        return Err(format!(
            "the settle must carry the block text, got {:?}",
            settled.thinking
        )
        .into());
    }
    if settled.redacted {
        return Err("a streamed block is not redacted".into());
    }
    if settled.elapsed_millis.is_none() {
        return Err("a call that streamed deltas measures its thinking".into());
    }
    if Some(settled.inference) != delta_inference {
        return Err(format!(
            "the settle must name the call the deltas named: settle {:?}, deltas {delta_inference:?}",
            settled.inference
        )
        .into());
    }
    Ok(())
}

/// WHEN the turn's config carries `Reasoning::Off`, THE chain DROPS every
/// reasoning delta and PUBLISHES no reasoning record, and THE ANSWER still
/// streams normally.
#[tokio::test]
async fn test_chain_reasoning_off_gate_publishes_nothing() -> Result<()> {
    // -- Setup & Fixtures: the same thinking script, with the gate closed.
    let fixture = RepetitionTurnFixture::new()?.with_reasoning_enabled(false);
    fixture.queue_turn(vec![vec![
        MockStreamEvent::reasoning_delta("step "),
        MockStreamEvent::reasoning_delta("two"),
        MockStreamEvent::Text("answer".to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]]);
    let mut records = fixture.bus.stream().subscribe_text();
    let mut settled = fixture.bus.stream().subscribe();
    let mut narrated = fixture.bus.narration().subscribe();

    // -- Exec
    fixture.turn(false).await?;

    // -- Check: neither lane carries a reasoning record.
    if !reasoning_chunks(&mut records).1.is_empty() {
        return Err("an Off turn must publish no reasoning delta".into());
    }
    if !narrated_reasoning_chunks(&mut narrated).is_empty() {
        return Err("an Off turn must narrate no reasoning delta".into());
    }
    if !settle_records(&mut settled).is_empty() {
        return Err("an Off turn must publish no reasoning settle".into());
    }
    Ok(())
}

/// WHEN the repetition ladder rejects an attempt and accepts its retry, THE
/// chain PUBLISHES one settle — the accepted retry's — and none for the
/// rejected attempt, so a retried call leaves exactly one settled rail.
#[tokio::test]
async fn test_chain_reasoning_retry_publishes_only_the_accepted_settle() -> Result<()> {
    // -- Setup & Fixtures: four turns below the ladder's threshold, so the fifth
    // is the first detection and its retry is accepted.
    let fixture = RepetitionTurnFixture::new()?;
    for _ in 0..4usize {
        fixture.queue_turn(vec![identical_text_turn(1)]);
        fixture.turn(false).await?;
    }
    // The fifth turn: a rejected attempt that thinks and repeats the same text,
    // then the accepted retry that thinks again and answers differently.
    fixture.queue_turn(vec![
        vec![
            MockStreamEvent::reasoning_delta("rejected thought"),
            MockStreamEvent::Text("I will do the thing. ".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
        vec![
            MockStreamEvent::reasoning_delta("accepted thought"),
            MockStreamEvent::Text("I changed my mind.".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);
    let mut records = fixture.bus.stream().subscribe_text();
    let mut settled = fixture.bus.stream().subscribe();

    // -- Exec
    let items = fixture.turn(false).await?;

    // -- Check: the attempt really was retried.
    if !items.iter().any(|item| {
        matches!(
            item,
            Ok(rig::agent::MultiTurnStreamItem::ModelTurnRetried { .. })
        )
    }) {
        return Err(format!("the fifth turn must be retried, got {items:?}").into());
    }

    // -- Check: both attempts reasoned, so the reasoning lane saw two calls...
    let (last_chunk_inference, chunks) = reasoning_chunks(&mut records);
    if chunks.len() != 2 {
        return Err(format!("each attempt streams its own delta, got {chunks:?}").into());
    }

    // -- Check: ...and only the accepted attempt published a settle.
    let settles = settle_records(&mut settled);
    if settles.len() != 1 {
        return Err(format!(
            "a retried call publishes one settle, not one per attempt, got {settles:?}"
        )
        .into());
    }
    let settled = &settles[0];
    if settled.thinking.as_deref() != Some("accepted thought") {
        return Err(format!(
            "the settle must be the accepted attempt's, got {:?}",
            settled.thinking
        )
        .into());
    }
    if settled.redacted {
        return Err("a streamed block is not redacted".into());
    }
    if Some(settled.inference) != last_chunk_inference {
        return Err(format!(
            "the settle must name the accepted call: settle {:?}, last delta {last_chunk_inference:?}",
            settled.inference
        )
        .into());
    }
    Ok(())
}

/// WHEN an accepted turn's content carries only a redacted reasoning block, THE
/// chain PUBLISHES `ReasoningSettled { thinking: None, redacted: true }`: a
/// withheld block streams no delta, so the settle is its only record.
#[tokio::test]
async fn test_chain_reasoning_redacted_settle_carries_no_text() -> Result<()> {
    // -- Setup & Fixtures: a whole reply whose content withholds the block.
    let fixture = RepetitionTurnFixture::new()?;
    fixture.queue_unary_turn(MockTurn::from_contents([
        rig::message::AssistantContent::Reasoning(rig::message::Reasoning {
            redacted: true,
            ..Default::default()
        }),
        rig::message::AssistantContent::text("done"),
    ]));
    let mut settled = fixture.bus.stream().subscribe();

    // -- Exec
    let answered = fixture.turn_unary().await?;
    if !answered {
        return Err("the unary turn must answer".into());
    }

    // -- Check
    let settles = settle_records(&mut settled);
    if settles.len() != 1 {
        return Err(format!("a redacted turn publishes one settle, got {settles:?}").into());
    }
    let settled = &settles[0];
    if settled.thinking.is_some() {
        return Err(format!(
            "a withheld block carries no text, got {:?}",
            settled.thinking
        )
        .into());
    }
    if !settled.redacted {
        return Err("the settle must say the block was withheld".into());
    }
    if settled.elapsed_millis.is_some() {
        return Err("a block that streamed no delta measures nothing".into());
    }
    Ok(())
}

// endregion: --- Tests

// region:    --- Support

/// The `(delta, aggregated)` pairs a thinking script must produce.
fn reasoning_expected() -> Vec<(String, String)> {
    vec![
        ("step ".to_string(), "step ".to_string()),
        ("two".to_string(), "step two".to_string()),
    ]
}

/// The reasoning deltas the record lane buffered, in publish order, with the
/// call id they named.
fn reasoning_chunks(
    rx: &mut Subscription<SessionRecord>,
) -> (Option<agnt_kernel::InferenceId>, Vec<(String, String)>) {
    let mut out = Vec::new();
    let mut inference = None;
    while let Ok(record) = rx.try_recv() {
        if let SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference: named,
            delta,
            aggregated,
        }) = record
        {
            inference = Some(named);
            out.push((delta, aggregated));
        }
    }
    (inference, out)
}

/// The reasoning deltas the narration lane buffered, in publish order.
fn narrated_reasoning_chunks(rx: &mut crate::bus::NarrationRx) -> Vec<(String, String)> {
    let mut out = Vec::new();
    while let Ok(event) = rx.try_recv() {
        if let agnt_kernel::bus::NarrationEvent::ReasoningChunk {
            delta, aggregated, ..
        } = event
        {
            out.push((delta, aggregated));
        }
    }
    out
}

/// Every settle record the subscriber buffered, in publish order.
fn settle_records(rx: &mut Subscription<SessionRecord>) -> Vec<Settled> {
    let mut out = Vec::new();
    while let Ok(record) = rx.try_recv() {
        if let SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference,
            thinking,
            redacted,
            elapsed_millis,
        }) = record
        {
            out.push(Settled {
                inference,
                thinking,
                redacted,
                elapsed_millis,
            });
        }
    }
    out
}

/// One settle record's payload.
#[derive(Debug)]
struct Settled {
    inference: agnt_kernel::InferenceId,
    thinking: Option<String>,
    redacted: bool,
    elapsed_millis: Option<u64>,
}

// endregion: --- Support
