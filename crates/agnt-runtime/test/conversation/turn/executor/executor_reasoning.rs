//! The reasoning a turn carries: rig's typed option, or the copilot raw key.

use rig::completion::request::CompletionRequest;
use rig::completion::{Effort, Reasoning};
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

use super::executor_test_support::*;
use super::test_utils::{MockResolver, test_compaction_config, test_config};
use super::*;
use crate::config::Config;

/// Run one session-less turn against `model` and answer the requests it sent.
async fn run_turn(config: &Config, model: MockCompletionModel) -> Result<Vec<CompletionRequest>> {
    let probe = model.clone();
    let shared_model = super::test_utils::shared_model_handle(model);
    let mut memory_state = make_memory_state(&tempfile::tempdir()?);
    let mut executor = TurnExecutor::new(
        config,
        &mut memory_state,
        default_tool_infra(crate::bus::Bus::default()),
        shared_model,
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
            MockResolver,
            None,
        )
        .await
        .map_err(|e| format!("turn should complete: {e:?}"))?;
    Ok(probe.requests())
}

/// The one request a turn sent.
fn only_request(requests: &[CompletionRequest]) -> Result<&CompletionRequest> {
    requests
        .first()
        .ok_or_else(|| "the turn must send one request".into())
}

/// A scripted stream that answers once with `reply`.
fn reply(text: &str) -> MockCompletionModel {
    MockCompletionModel::from_stream_turns([[
        MockStreamEvent::Text(text.to_string()),
        MockStreamEvent::final_response_with_default_usage(),
    ]])
}

// region:    --- Copilot: the raw key

/// A copilot effort reaches the request as the raw `reasoning_effort` key, and
/// the persona's own params survive the merge.
#[tokio::test]
async fn test_executor_reasoning_copilot_effort_merges_the_raw_key() -> Result<()> {
    // -- Setup & Fixtures: the persona baseline carries a key of its own.
    let config = Config {
        provider: "copilot".to_string(),
        reasoning: Some(Reasoning::Effort(Effort::High)),
        additional_params: Some(serde_json::json!({ "verbosity": "low" })),
        ..test_config()
    };

    // -- Exec
    let requests = run_turn(&config, reply("done")).await?;

    // -- Check
    let request = only_request(&requests)?;
    let params = request
        .additional_params
        .as_ref()
        .ok_or("the run must carry the merged params")?;
    assert_eq!(
        params.get("reasoning_effort"),
        Some(&serde_json::json!("high")),
        "the level's wire word must reach the raw key"
    );
    assert_eq!(
        params.get("verbosity"),
        Some(&serde_json::json!("low")),
        "the persona baseline must survive the merge"
    );
    assert_eq!(
        request.options.reasoning, None,
        "the copilot Chat route refuses the typed option"
    );
    Ok(())
}

/// Reasoning off on copilot sends the word `none` through the same key.
#[tokio::test]
async fn test_executor_reasoning_copilot_off_merges_none() -> Result<()> {
    // -- Setup & Fixtures
    let config = Config {
        provider: "copilot".to_string(),
        reasoning: Some(Reasoning::Off),
        ..test_config()
    };

    // -- Exec
    let requests = run_turn(&config, reply("done")).await?;

    // -- Check
    let params = only_request(&requests)?
        .additional_params
        .as_ref()
        .ok_or("the run must carry the raw key")?;
    assert_eq!(
        params.get("reasoning_effort"),
        Some(&serde_json::json!("none")),
        "reasoning off is the word `none` on the wire"
    );
    Ok(())
}

// endregion: --- Copilot: the raw key

// region:    --- Typed option

/// Every other provider carries the reasoning on the run's typed options.
#[tokio::test]
async fn test_executor_reasoning_typed_providers_carry_the_option() -> Result<()> {
    for provider in ["openai", "anthropic", "gemini", "ollama"] {
        // -- Setup & Fixtures
        let config = Config {
            provider: provider.to_string(),
            reasoning: Some(Reasoning::Effort(Effort::High)),
            ..test_config()
        };

        // -- Exec
        let requests = run_turn(&config, reply("done")).await?;

        // -- Check
        let request = only_request(&requests)?;
        assert_eq!(
            request.options.reasoning,
            Some(Reasoning::Effort(Effort::High)),
            "{provider} must carry the typed effort"
        );
        assert!(
            request.additional_params.is_none(),
            "{provider} must not take the raw copilot key"
        );
    }
    Ok(())
}

/// Reasoning off rides the typed option too, and rig encodes it per provider.
#[tokio::test]
async fn test_executor_reasoning_typed_provider_carries_off() -> Result<()> {
    // -- Setup & Fixtures
    let config = Config {
        provider: "openai".to_string(),
        reasoning: Some(Reasoning::Off),
        ..test_config()
    };

    // -- Exec
    let requests = run_turn(&config, reply("done")).await?;

    // -- Check
    assert_eq!(
        only_request(&requests)?.options.reasoning,
        Some(Reasoning::Off),
        "reasoning off must reach the wire as the typed option"
    );
    Ok(())
}

/// A turn with no reasoning sends neither the typed field nor the raw key.
#[tokio::test]
async fn test_executor_reasoning_absent_sends_nothing() -> Result<()> {
    // -- Setup & Fixtures: `test_config()` selects no reasoning.
    let config = test_config();

    // -- Exec
    let requests = run_turn(&config, reply("done")).await?;

    // -- Check
    let request = only_request(&requests)?;
    assert_eq!(
        request.options.reasoning, None,
        "no reasoning must leave the typed field unset"
    );
    assert!(
        request.additional_params.is_none(),
        "no reasoning must send no raw key"
    );
    Ok(())
}

// endregion: --- Typed option
