use super::*;

/// WHEN rig reports `ModelTurnRetried`, THE executor SHALL publish the typed
/// `InferenceOutputReset` and SHALL NOT publish an `InferenceStopped` carrying
/// an empty reason.
///
/// The distinction is the variant: a drawer that drops the provisional output
/// matches the event, it never inspects a stop reason to learn one. The
/// escalation ladder is driven through `execute()` itself, so the retry runs
/// inside the executor's own stream loop — the place the publish lives.
///
/// The publish is per retry, not per `execute()` call: rig reports one
/// `ModelTurnRetried` for each attempt it discards, and every discarded attempt
/// owns one provisional output. The fixture therefore pins ONE retry — the
/// fifth identical turn trips the threshold to `First`, and the attempt after it
/// carries distinct content, so the ladder resets and the stream completes
/// instead of escalating into further retries. Six model calls: five turns plus
/// the one retry. A fixture that left the retried turn identical would run the
/// whole ladder — two steering cycles, each (First, Backoff, Backoff, Stop),
/// the second resuming at `First` after `reset_ladder()` — and each of its six
/// retries would publish its own reset.
#[tokio::test]
async fn test_executor_model_turn_retried_publishes_the_typed_output_reset() -> Result<()> {
    // -- Setup & Fixtures
    let config = test_config();
    let temp_dir = tempfile::tempdir()?;
    let session_id = "test-output-reset";
    let mut memory_state = make_memory_state(&temp_dir);
    let bus = crate::bus::Bus::default();
    // Subscribe BEFORE the turns run — a ring does not buffer for later
    // subscribers.
    let mut collector = super::test_utils::BusEventCollector::subscribe(&bus);
    // SHARED repetition state, so the ladder escalates across `execute()` calls.
    let output_repetition = shared_repetition_state();
    let identical_turn = vec![
        MockStreamEvent::Text("I will do the thing.".to_string()),
        MockStreamEvent::final_response_with_total_tokens(1),
    ];
    let distinct_turn = vec![
        MockStreamEvent::Text("I changed my mind.".to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ];
    // Calls 1-4 run turns 1-4 (consecutive 1-4, below the threshold); call 5's
    // turn 5 trips it, and the retry consumes the distinct turn.
    let mut script: Vec<Vec<MockStreamEvent>> = (0..5).map(|_| identical_turn.clone()).collect();
    script.push(distinct_turn);
    let model = MockCompletionModel::from_stream_turns(script);
    let probe = model.clone();
    let shared_model = super::test_utils::shared_model_handle(model);

    // -- Exec: turns 1-4 stay below the threshold; the 5th escalates to First
    // and its steering retry runs inside that call.
    for _ in 0..5usize {
        let mut infra = default_tool_infra(bus.clone());
        infra.output_repetition = Arc::clone(&output_repetition);
        let mut executor = make_executor(&config, &mut memory_state, shared_model.clone(), infra);
        let _ = executor
            .execute(
                ExecuteInput {
                    prompt: "hello".to_string(),
                    preamble: None,
                    augmentation: None,
                    context: None,
                    span: nu_protocol::Span::test_data(),
                    task_id: None,
                },
                MockResolver,
                Some(session_id),
            )
            .await;
    }
    let observations = collector.drain();

    // -- Check
    let resets = observations
        .iter()
        .filter(|observation| observation.is_output_reset())
        .count();
    assert_eq!(
        probe.request_count(),
        6,
        "five turns plus exactly one retry: the fixture must pin ONE retry"
    );
    assert_eq!(
        resets, 1,
        "the one retry must publish exactly one typed output reset"
    );
    let empty_stops = observations
        .iter()
        .filter(|observation| {
            observation
                .stopped_reason()
                .is_some_and(|reason| reason.trim().is_empty())
        })
        .count();
    assert_eq!(
        empty_stops, 0,
        "the retry must not publish an empty-reason stop"
    );
    Ok(())
}
