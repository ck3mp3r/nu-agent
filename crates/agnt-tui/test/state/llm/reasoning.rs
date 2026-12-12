//! The reasoning rail: the live spinner, the elapsed one-liner, the redacted
//! placeholder, the per-rail toggle, the retry discard that pairs with the text
//! lane, and the replayed rail.

use super::*;

use agnt_kernel::{InferenceId, InferenceRecord};
use agnt_render::transcript::entry::{ReasoningEntry, TranscriptEntry as Entry};
use agnt_render::transcript::renderer::ItemStatus;

// region:    --- Fixtures

/// One streamed reasoning delta, as the record lane publishes it.
fn reasoning_chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningChunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

/// One streamed answer delta of the named call, on the record lane.
fn answer_chunk(inference: InferenceId, aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Chunk {
        inference,
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

/// One settled reasoning block, as the turn-finished arm publishes it.
fn reasoning_settled(
    inference: InferenceId,
    thinking: Option<&str>,
    redacted: bool,
    elapsed_millis: Option<u64>,
) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference,
        thinking: thinking.map(str::to_string),
        redacted,
        elapsed_millis,
    })
}

/// Every reasoning rail the transcript holds, in order.
fn rails(state: &AppState) -> Vec<&ReasoningEntry> {
    state
        .transcript
        .entries()
        .iter()
        .filter_map(|entry| match entry {
            Entry::Reasoning(reasoning) => Some(reasoning),
            _ => None,
        })
        .collect()
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN a call streams reasoning deltas, THE TUI SHOWS one rail entry with a
/// live spinner that carries the accumulated text, and a later delta of the same
/// call does not push a second one.
#[test]
fn test_state_llm_reasoning_chunks_open_one_live_rail() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();

    // -- Exec: two deltas of the same call, on the record lane.
    let first = reduce_llm(&mut state, reasoning_chunk(inference, "step"));
    let second = reduce_llm(&mut state, reasoning_chunk(inference, "step two"));

    // -- Check
    assert!(first, "the first chunk opens the rail");
    assert!(
        second,
        "a later chunk stores its text and reports the change"
    );
    let rails = rails(&state);
    assert_eq!(rails.len(), 1, "one rail per call");
    assert_eq!(rails[0].status, ItemStatus::InProgress, "the rail spins");
    assert_eq!(
        rails[0].thinking.as_deref(),
        Some("step two"),
        "the streaming rail carries the text it streamed so far"
    );
    Ok(())
}

/// WHEN the call settles, THE rail MORPHS in place into the one-liner with the
/// call's elapsed thinking time, and the text waits for the surface to open it.
#[test]
fn test_state_llm_reasoning_settle_morphs_the_rail_in_place() -> Result<()> {
    // -- Setup & Fixtures: a live rail from a streamed delta.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "let me think"));

    // -- Exec
    let changed = reduce_llm(
        &mut state,
        reasoning_settled(inference, Some("let me think"), false, Some(1_240)),
    );

    // -- Check
    assert!(changed, "the settle repaints");
    let rails = rails(&state);
    assert_eq!(
        rails.len(),
        1,
        "the settle morphs, never pushes a second row"
    );
    assert_eq!(rails[0].status, ItemStatus::Done, "the spinner stops");
    assert_eq!(
        rails[0].summary(),
        "1.2s",
        "the one-liner is the elapsed time, not the text length"
    );
    assert_eq!(
        rails[0].thinking.as_deref(),
        Some("let me think"),
        "the expansion draws the settled text"
    );
    assert!(
        state.transcript.reasoning_stream_start.is_some(),
        "the rail's boundary outlives the settle, so a retry can still cut it"
    );
    Ok(())
}

/// WHEN a settled block is redacted, THE rail RENDERS the withheld placeholder
/// and no text, and no empty entry appears beside it.
#[test]
fn test_state_llm_reasoning_redacted_settle_shows_the_placeholder() -> Result<()> {
    // -- Setup & Fixtures: a redacted block streams no delta, so no rail exists.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();

    // -- Exec
    let changed = reduce_llm(
        &mut state,
        reasoning_settled(inference, None, true, Some(2_000)),
    );

    // -- Check
    assert!(changed, "the settle places the rail");
    let rails = rails(&state);
    assert_eq!(rails.len(), 1, "exactly one rail, no empty companion");
    assert!(
        rails[0].thinking.is_none(),
        "a redacted block carries no text"
    );
    assert_eq!(
        rails[0].summary(),
        "thinking withheld",
        "the placeholder wins over the elapsed measure"
    );
    Ok(())
}

/// WHEN the retry arm resets the text lane, THE reasoning lane TRUNCATES at the
/// same boundary — even though the rejected attempt already settled — so a
/// retried call leaves exactly one settled rail entry.
#[test]
fn test_state_llm_reasoning_lane_truncates_with_the_text_retry() -> Result<()> {
    // -- Setup & Fixtures: the producer's worst case, the rejected attempt's
    // settle folding BEFORE the reset.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "thinking"));
    reduce_llm(&mut state, answer_chunk(inference, "provisional answer"));
    reduce_llm(
        &mut state,
        reasoning_settled(inference, Some("thinking"), false, Some(1_000)),
    );
    let rail_start = state
        .transcript
        .reasoning_stream_start
        .ok_or("the rail's boundary must outlive the settle")?;
    assert_eq!(
        rails(&state).len(),
        1,
        "the rejected attempt settles one rail"
    );

    // -- Exec
    let changed = reduce_llm(&mut state, NarrationEvent::InferenceOutputReset);

    // -- Check: the settled rail of the rejected attempt is cut with the answer.
    assert!(changed, "the discard repaints");
    assert_eq!(
        state.transcript.len(),
        rail_start,
        "both lanes are cut back"
    );
    assert!(
        rails(&state).is_empty(),
        "the rejected attempt's settled rail is discarded"
    );
    assert!(state.transcript.reasoning_stream_start.is_none());

    // -- Exec & Check: the retry's own rail and settle leave exactly one entry.
    let retry = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(retry, "second pass"));
    reduce_llm(
        &mut state,
        reasoning_settled(retry, Some("second pass"), false, Some(1_500)),
    );
    let rails = rails(&state);
    assert_eq!(rails.len(), 1, "a retried call leaves one settled rail");
    assert_eq!(rails[0].status, ItemStatus::Done);
    assert_eq!(rails[0].summary(), "1.5s");
    Ok(())
}

/// WHEN a call completes, THE rail STOPS even when its canonical content carried
/// no reasoning block: a provider that streams thinking and then withholds the
/// block must not leave a spinner behind.
#[test]
fn test_state_llm_reasoning_completion_stops_an_unsettled_rail() -> Result<()> {
    // -- Setup & Fixtures: a rail that streamed, and no settle for it.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "still thinking"));

    // -- Exec
    reduce_llm(
        &mut state,
        inference_completed(10, 20, Some(30), None, false),
    );

    // -- Check: the spinner stops, the rail keeps its place, and a retry reset
    // can still cut it.
    let rails = rails(&state);
    assert_eq!(rails.len(), 1);
    assert_eq!(
        rails[0].status,
        ItemStatus::Done,
        "a completed call leaves no spinner"
    );
    assert!(
        state.transcript.reasoning_stream_start.is_some(),
        "the boundary stays open for a retry's reset"
    );
    Ok(())
}

/// A stop closes an open rail: the spinner never outlives the call.
#[test]
fn test_state_llm_reasoning_stop_closes_the_live_rail() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "still thinking"));

    // -- Exec
    reduce_llm(
        &mut state,
        inference_stopped("the user cancelled".to_string()),
    );

    // -- Check
    let rails = rails(&state);
    assert_eq!(rails.len(), 1);
    assert_eq!(
        rails[0].status,
        ItemStatus::Cancelled,
        "a stopped call shows a cancelled rail, never a spinner"
    );
    Ok(())
}

/// WHEN a session rehydrates, THE replayed records RESTORE the same rails and
/// redacted placeholders, with no live spinner and no elapsed measure — the
/// store keeps no timing.
#[test]
fn test_state_llm_reasoning_replays_as_settled_rails() -> Result<()> {
    // -- Setup & Fixtures: the log a replay folds, in publication order.
    let mut state = AppState::default();
    let inference = InferenceId::mint();

    // -- Exec
    crate::state::hydration::replay_records(
        &mut state,
        [
            reasoning_chunk(inference, "replayed thought"),
            reasoning_settled(inference, Some("replayed thought"), false, None),
            reasoning_settled(InferenceId::mint(), None, true, None),
        ],
    );

    // -- Check
    let rails = rails(&state);
    assert_eq!(rails.len(), 2, "one rail per replayed call");
    assert!(
        rails.iter().all(|rail| rail.status == ItemStatus::Done),
        "no live spinner replays"
    );
    assert_eq!(
        rails[0].summary(),
        "",
        "a replayed rail shows no elapsed measure"
    );
    assert_eq!(
        rails[0].thinking.as_deref(),
        Some("replayed thought"),
        "the rail keeps the stored text for its expansion"
    );
    assert_eq!(rails[1].summary(), "thinking withheld");
    Ok(())
}

/// WHEN the Ctrl-t toggle opens a streaming rail, THE NEXT FRAME draws the text the
/// call streamed so far below the rail's line, and the rail keeps spinning.
#[test]
fn test_state_llm_reasoning_expansion_draws_the_streamed_text() -> Result<()> {
    // -- Setup & Fixtures: one rail whose text wraps at 40 columns.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(
        &mut state,
        reasoning_chunk(inference, &vec!["thinking"; 40].join(" ")),
    );
    state.transcript.rebuild_height_index(40);
    let collapsed_rows = state.transcript.total_visual_rows();

    // -- Exec: the user opens the rail while the call is still thinking.
    let rail = state
        .transcript
        .entry_at_visual_row(0)
        .ok_or("the rail covers the first row")?;
    let changed = state.transcript.toggle_reasoning_at(rail);
    state.transcript.ensure_height_index(40);

    // -- Check
    assert!(changed, "the toggle reports the expansion");
    assert!(
        state.transcript.total_visual_rows() > collapsed_rows,
        "an open streaming rail draws its text, so the frame grows"
    );
    assert_eq!(
        rails(&state)[0].status,
        ItemStatus::InProgress,
        "the text is live, not a settle"
    );
    Ok(())
}

/// WHILE a rail is open, a burst of deltas inside one paint window re-measures
/// the rail once — the deferral the markdown fold established.
#[test]
fn test_state_llm_reasoning_stream_burst_measures_once_per_frame() -> Result<()> {
    // -- Setup & Fixtures: an open rail at 40 columns.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "one"));
    state.transcript.rebuild_height_index(40);
    let rail = state
        .transcript
        .entry_at_visual_row(0)
        .ok_or("the rail covers the first row")?;
    assert!(state.transcript.toggle_reasoning_at(rail));
    let before = state.transcript.remeasured_total();

    // -- Exec: three deltas inside one paint window, then the frame.
    for text in ["one two", "one two three", "one two three four"] {
        reduce_llm(&mut state, reasoning_chunk(inference, text));
    }
    state.transcript.ensure_height_index(40);

    // -- Check
    assert_eq!(
        state.transcript.remeasured_total() - before,
        1,
        "the frame measures the rail once for the whole burst"
    );
    Ok(())
}

/// WHILE the rail is collapsed, a delta bumps the entry revision and leaves the
/// measured row count at the one-liner.
#[test]
fn test_state_llm_reasoning_collapsed_delta_repaints_without_growing() -> Result<()> {
    // -- Setup & Fixtures
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "a thought"));
    state.transcript.rebuild_height_index(40);
    let rail = state
        .transcript
        .len()
        .checked_sub(1)
        .ok_or("the chunk pushes the rail")?;
    let before = state
        .transcript
        .entry_version(rail)
        .ok_or("the rail carries a version")?;
    let collapsed_rows = state.transcript.total_visual_rows();

    // -- Exec
    reduce_llm(
        &mut state,
        reasoning_chunk(inference, "a thought, still going"),
    );
    state.transcript.ensure_height_index(40);

    // -- Check
    let after = state
        .transcript
        .entry_version(rail)
        .ok_or("the rail keeps its version")?;
    assert_eq!(after.id, before.id, "the rail keeps its identity");
    assert_ne!(
        after.revision, before.revision,
        "the fold marks the rail for repaint"
    );
    assert_eq!(
        state.transcript.total_visual_rows(),
        collapsed_rows,
        "a collapsed rail measures its one-liner only"
    );
    Ok(())
}

/// WHEN a streaming rail settles, THE settled text REPLACES the streamed text in
/// place and the rail the user opened stays open.
#[test]
fn test_state_llm_reasoning_settle_replaces_the_streamed_text_in_place() -> Result<()> {
    // -- Setup & Fixtures: an open rail mid-stream.
    let mut state = busy_state_with_clean_transcript();
    let inference = InferenceId::mint();
    reduce_llm(&mut state, reasoning_chunk(inference, "streamed so far"));
    let rail = state
        .transcript
        .len()
        .checked_sub(1)
        .ok_or("the chunk pushes the rail")?;
    assert!(state.transcript.toggle_reasoning_at(rail));

    // -- Exec
    let changed = reduce_llm(
        &mut state,
        reasoning_settled(inference, Some("the whole thought"), false, Some(1_500)),
    );

    // -- Check
    assert!(changed, "the settle repaints");
    let rails = rails(&state);
    assert_eq!(rails.len(), 1, "the settle morphs, never pushes a row");
    assert_eq!(
        rails[0].thinking.as_deref(),
        Some("the whole thought"),
        "the settled text replaces the streamed text"
    );
    assert!(
        state.transcript.is_reasoning_expanded(rail),
        "the expansion the user opened survives the settle"
    );
    Ok(())
}

// endregion: --- Tests
