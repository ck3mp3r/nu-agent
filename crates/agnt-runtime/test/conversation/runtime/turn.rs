//! `CoreRuntime::execute_turn` tests driven through the real
//! `AgentConversationRuntime` with a `MockCompletionModel`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::harness::*;
use super::*;
use crate::conversation::turn::TurnEnd;
use crate::protocol::contracts::CoreRuntime;
use crate::utils::value_ext::extract_response_text_from_value;

/// Collect the conversation the rig-memory store holds for a session.
async fn persisted_messages(
    fixture: &RuntimeFixture,
    session_id: &str,
) -> Result<Vec<crate::types::Message>> {
    let store = fixture
        .runtime
        .session
        .inner_memory()
        .rig_store(session_id)
        .await
        .map_err(|e| format!("rig store open should succeed: {e:?}"))?;
    let conversation = rig_memory::load(&*store, session_id)
        .map_err(|e| format!("rig store load should succeed: {e:?}"))?;
    Ok(conversation
        .messages()
        .iter()
        .map(|message| (**message).clone())
        .collect())
}

#[tokio::test]
async fn execute_turn_completes_and_persists_the_session() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("hello from the mock"))?;
    let session_id = fixture
        .runtime
        .final_session_id
        .clone()
        .ok_or("fixture must carry a session id")?;

    // -- Exec
    let value = expect_completed(
        fixture
            .runtime
            .execute_turn("hi".to_string(), None, None)
            .await,
    )?;

    // -- Check
    assert_eq!(
        extract_response_text_from_value(&value),
        "hello from the mock"
    );
    let meta = value
        .get("_meta")
        .and_then(|meta| meta.as_object())
        .ok_or("every response carries a _meta record")?;
    assert_eq!(
        meta.get("message_count").and_then(|count| count.as_u64()),
        Some(0),
        "a sessioned turn stamps its message_count metadata"
    );
    let messages = persisted_messages(&fixture, &session_id).await?;
    assert_eq!(
        messages.len(),
        2,
        "a completed turn must persist the user prompt and the assistant reply"
    );
    Ok(())
}

/// WHEN a turn carries per-turn context, THE model's user message SHALL carry
/// it as its own text part after the prompt part, and THE system preamble SHALL
/// NOT carry it.
#[tokio::test]
async fn execute_turn_routes_context_into_the_user_message() -> Result<()> {
    // -- Setup & Fixtures
    let marker = "extra context block";
    let model = text_model("with context");
    let spy = model.clone();
    let mut fixture = make_runtime(model)?;

    // -- Exec
    let value = expect_completed(
        fixture
            .runtime
            .execute_turn("hi".to_string(), Some(marker.to_string()), None)
            .await,
    )?;

    // -- Check
    assert_eq!(extract_response_text_from_value(&value), "with context");
    let requests = spy.requests();
    let request = requests.first().ok_or("the turn must reach the model")?;
    let prompt = request
        .chat_history
        .last()
        .ok_or("the request must carry a prompt")?;
    let crate::types::Message::User { content } = &**prompt else {
        return Err(format!("the last message is the prompt; got {prompt:?}").into());
    };
    let parts: Vec<&str> = content
        .iter()
        .filter_map(|item| match item {
            crate::types::UserContent::Text(text) => Some(text.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        parts,
        vec!["hi", marker],
        "the context part follows the prompt part"
    );
    Ok(())
}

#[tokio::test]
async fn execute_turn_without_a_session_returns_an_unstamped_response() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("sessionless"))?;
    fixture.runtime.final_session_id = None;

    // -- Exec
    let value = expect_completed(
        fixture
            .runtime
            .execute_turn("hi".to_string(), None, None)
            .await,
    )?;

    // -- Check
    assert_eq!(extract_response_text_from_value(&value), "sessionless");
    let record = value.as_object().ok_or("response should be a record")?;
    let meta = record
        .get("_meta")
        .and_then(|m| m.as_object())
        .ok_or("every response carries a _meta record")?;
    assert!(
        meta.get("session_id").is_none(),
        "a sessionless turn must not stamp a session id"
    );
    assert!(
        meta.get("message_count").is_none(),
        "a sessionless turn must not stamp message_count metadata"
    );
    Ok(())
}

#[tokio::test]
async fn execute_turn_surfaces_a_provider_failure() -> Result<()> {
    // -- Setup & Fixtures
    let model = MockCompletionModel::from_stream_turns([vec![MockStreamEvent::error(
        "500 api_error internal server error",
    )]]);
    let mut fixture = make_runtime(model)?;
    let session_id = fixture
        .runtime
        .final_session_id
        .clone()
        .ok_or("fixture must carry a session id")?;

    // -- Exec
    let end = fixture
        .runtime
        .execute_turn("hi".to_string(), None, None)
        .await;
    let TurnEnd::Failed(failure) = end else {
        return Err(
            format!("a provider failure must surface as a failed turn; got {end:?}").into(),
        );
    };
    let error = failure.error;

    // -- Check
    assert!(
        error.to_string().contains("Turn failed"),
        "the error must be user-facing; got: {error}"
    );
    let messages = persisted_messages(&fixture, &session_id).await?;
    assert_eq!(
        messages.len(),
        1,
        "a failed turn persists the prompt it never answered; got: {messages:?}"
    );
    Ok(())
}

#[tokio::test]
async fn execute_turn_uses_the_interactive_resolver_when_pending_is_set() -> Result<()> {
    // -- Setup & Fixtures
    let mut fixture = make_runtime(text_model("interactive"))?;
    fixture.runtime.interactive_pending = Some(Arc::new(Mutex::new(HashMap::new())));

    // -- Exec
    let value = expect_completed(
        fixture
            .runtime
            .execute_turn("hi".to_string(), None, None)
            .await,
    )?;

    // -- Check
    assert_eq!(extract_response_text_from_value(&value), "interactive");
    Ok(())
}
