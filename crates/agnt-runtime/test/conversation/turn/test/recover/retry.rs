//! Retry-persistence tests: a retry persists the failed attempt's delta before
//! it re-runs, so the next attempt loads the work the previous one committed.

use super::*;

/// A backoff retry persists the failed attempt's delta before re-running. A
/// plain attempt's delta carries no prompt, so the store holds only the retry's
/// own success save: one prompt row and one reply.
#[tokio::test]
async fn backoff_retry_persists_the_failed_attempt_delta() -> Result<()> {
    // -- Setup & Fixtures
    let config = Config {
        max_retries: Some(3),
        retry_base_delay_ms: Some(1),
        ..Config::default()
    };
    let mut memory_state = MemoryState::new(RigStoreConfig::in_memory());
    let session_id = "test-recover-backoff-retry";
    // Turn 1: retryable provider error. Turn 2: success.
    let model = MockCompletionModel::from_stream_turns([
        vec![MockStreamEvent::error(
            "500 api_error internal server error",
        )],
        vec![
            MockStreamEvent::Text("recovered".to_string()),
            MockStreamEvent::final_response_with_default_usage(),
        ],
    ]);

    // -- Exec
    let outcome = {
        let mut executor = TurnExecutor::new(
            &config,
            &mut memory_state,
            tool_infra(crate::bus::Bus::default()),
            shared_handle(model),
            test_compaction_config(crate::bus::Bus::default()),
        );
        executor
            .execute(
                ExecuteInput {
                    prompt: "hello".to_string(),
                    preamble: None,
                    augmentation: None,
                    context: None,
                    span: nu_protocol::Span::test_data(),
                    task_id: None,
                },
                MockResolver(PermissionDecision::Allow),
                Some(session_id),
            )
            .await
            .map_err(|e| format!("the backoff retry should recover the turn: {e:?}"))?
    };

    // -- Check
    assert!(
        matches!(outcome, ExecuteOutcome::Completed),
        "the backoff retry must complete the turn"
    );
    let messages = stored(&memory_state, session_id).await?;
    assert_eq!(
        messages.len(),
        2,
        "the retry's save carries the request once; got {messages:?}"
    );
    assert_eq!(messages[0], Message::user("hello"));
    let Message::Assistant(assistant) = &messages[1] else {
        return Err("the retry's reply must be persisted as an assistant message".into());
    };
    assert!(
        matches!(&assistant.content[0], AssistantContent::Text(text) if text.text == "recovered"),
        "the retry's reply is persisted; got {messages:?}"
    );
    Ok(())
}
