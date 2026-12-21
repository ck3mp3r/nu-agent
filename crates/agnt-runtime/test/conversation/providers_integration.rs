use super::*;

use super::clients::{build_copilot_client, build_http_client};
use crate::utils::env_map::EnvMap;
use rig::http_client::ReqwestClient;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Write a live cached Copilot session key into `dir`, as a completed login would.
fn seed_cached_session_key(dir: &std::path::Path) -> Result<()> {
    std::fs::write(
        dir.join("copilot.json"),
        serde_json::json!({ "token": "tid=cached-session", "expires_at": i64::MAX }).to_string(),
    )?;
    Ok(())
}

#[tokio::test]
async fn build_copilot_client_no_auth_returns_ok() -> Result<()> {
    // With no credential in config or environment, the client resolves through
    // rig's `Authenticator`. A live cached session key is reused, so the build
    // succeeds without a network call.
    use crate::config::Config;
    use crate::utils::env_map::EnvMap;

    // Empty env map and a temp token dir keep the test off the real environment
    // and away from any cached OAuth tokens.
    let token_dir = tempfile::TempDir::new()?;
    seed_cached_session_key(token_dir.path())?;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "gpt-4".to_string(),
        reasoning: None,
        api_key: None,
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    let result = build_copilot_client(
        &config,
        &EnvMap::new(),
        Some(token_dir.path()),
        ReqwestClient::from(build_http_client(None)?),
    )
    .await;

    assert!(
        result.is_ok(),
        "a live cached session key builds without a network call. Got: {:?}",
        result.err()
    );
    Ok(())
}

#[tokio::test]
async fn build_copilot_client_oauth_path_succeeds_at_build_time() -> Result<()> {
    // With no credential in config or environment, the client resolves through
    // rig's `Authenticator`. A live cached session key is reused, so the build
    // succeeds without a network call.
    use crate::config::Config;
    use crate::utils::env_map::EnvMap;

    let token_dir = tempfile::TempDir::new()?;
    seed_cached_session_key(token_dir.path())?;

    let config = Config {
        provider: "copilot".to_string(),
        provider_kind: None,
        catalog: None,
        model: "gpt-4".to_string(),
        reasoning: None,
        api_key: None,
        base_url: None,
        temperature: None,
        max_tokens: None,
        max_context_tokens: None,
        max_output_tokens: None,
        max_tool_turns: None,
        preamble: None,
        read_timeout_secs: None,
        max_tool_result_bytes: None,
        model_context_tokens: None,
        context_warning_threshold: None,
        max_retries: None,
        retry_base_delay_ms: None,
        output_budget_empty_remedy: None,
        output_budget_remedy_mode: None,
        output_budget_raise_enabled: None,
        output_budget_raise_multiplier: None,
        output_budget_raise_cap: None,
        repetition_guard: None,
        max_tool_calls_per_subturn: None,
        additional_params: None,
        a2a_enabled: None,
        on_prompt_budget_tokens: None,
        plugin_path: None,
        session_store_type: None,
        pricing: None,
    };

    let result = build_copilot_client(
        &config,
        &EnvMap::new(),
        Some(token_dir.path()),
        ReqwestClient::from(build_http_client(None)?),
    )
    .await;

    assert!(
        result.is_ok(),
        "a live cached session key builds without a network call. Got: {:?}",
        result.err()
    );
    Ok(())
}

// ========================================================================
// HTTP client timeout tests
// ========================================================================

#[test]
fn build_http_client_returns_configured_client()
-> std::result::Result<(), Box<dyn std::error::Error>> {
    let client = super::clients::build_http_client(None)?;
    drop(client);
    Ok(())
}

#[test]
fn build_ollama_client_with_base_url_succeeds() {
    use crate::config::Config;

    let config = Config {
        api_key: None,
        base_url: Some("http://localhost:11434".to_string()),
        ..Config::default()
    };
    let result = super::build_ollama_client(&config);
    assert!(result.is_ok());
}

#[test]
fn build_ollama_client_with_api_key_succeeds() {
    use crate::config::Config;

    let config = Config {
        api_key: Some("test-api-key".to_string()),
        base_url: Some("http://localhost:11434".to_string()),
        ..Config::default()
    };
    let result = super::build_ollama_client(&config);
    assert!(result.is_ok());
}

// ========================================================================
// rig 0.43 client construction: base_url and route propagation
// ========================================================================

#[test]
fn build_openai_client_sets_base_url_on_config() -> Result<()> {
    use crate::config::Config;

    // -- Setup & Fixtures
    let config = Config {
        api_key: Some("sk-fake".to_string()),
        base_url: Some("http://localhost:8080/v1".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_openai_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().base_url, "http://localhost:8080/v1");
    Ok(())
}

#[test]
fn build_openai_client_with_base_url_uses_chat_route() -> Result<()> {
    use crate::config::Config;
    use rig::providers::openai::Route;

    // -- Setup & Fixtures
    let config = Config {
        api_key: Some("sk-fake".to_string()),
        base_url: Some("http://localhost:8080/v1".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_openai_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().completion_route(), Route::Chat);
    Ok(())
}

#[test]
fn build_openai_client_without_base_url_uses_responses_route() -> Result<()> {
    use crate::config::Config;
    use rig::providers::openai::Route;

    // -- Setup & Fixtures
    let config = Config {
        api_key: Some("sk-fake".to_string()),
        base_url: None,
        ..Config::default()
    };

    // -- Exec
    let client = build_openai_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().completion_route(), Route::Responses);
    Ok(())
}

#[test]
fn build_anthropic_client_sets_base_url_on_config() -> Result<()> {
    use crate::config::Config;

    // -- Setup & Fixtures
    let config = Config {
        api_key: Some("sk-ant-fake".to_string()),
        base_url: Some("http://localhost:8080".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_anthropic_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().base_url, "http://localhost:8080");
    Ok(())
}

#[test]
fn build_ollama_client_sets_base_url_on_config() -> Result<()> {
    use crate::config::Config;

    // -- Setup & Fixtures
    let config = Config {
        api_key: None,
        base_url: Some("http://localhost:11434".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_ollama_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().base_url, "http://localhost:11434");
    Ok(())
}

#[test]
fn build_ollama_client_without_api_key_leaves_secret_empty() -> Result<()> {
    use crate::config::Config;

    // -- Setup & Fixtures
    let config = Config {
        api_key: None,
        base_url: Some("http://localhost:11434".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_ollama_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert!(client.config().api_key.is_empty());
    Ok(())
}

#[test]
fn build_ollama_client_with_api_key_sets_secret() -> Result<()> {
    use crate::config::Config;

    // -- Setup & Fixtures
    let config = Config {
        api_key: Some("test-api-key".to_string()),
        base_url: Some("http://localhost:11434".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_ollama_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().api_key.expose(), "test-api-key");
    Ok(())
}

#[tokio::test]
async fn build_copilot_client_sets_base_url_on_config() -> Result<()> {
    use crate::config::Config;

    // -- Setup & Fixtures
    let config = Config {
        api_key: Some("fake-token".to_string()),
        base_url: Some("http://localhost:9999".to_string()),
        ..Config::default()
    };

    // -- Exec
    let client = build_copilot_client(
        &config,
        &EnvMap::new(),
        None,
        ReqwestClient::from(build_http_client(None)?),
    )
    .await
    .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(client.config().base_url, "http://localhost:9999");
    Ok(())
}

// ========================================================================
// Phase 1b: CachedProviderClient, resolve_provider_type, ClientCacheKey
// ========================================================================

#[tokio::test]
async fn cached_provider_client_copilot_variant_holds_client() -> Result<()> {
    use crate::config::Config;

    let config = Config {
        provider: "copilot".to_string(),
        model: "gpt-4".to_string(),
        api_key: Some("fake-token".to_string()),
        ..Config::default()
    };
    let client = build_copilot_client(
        &config,
        &EnvMap::new(),
        None,
        ReqwestClient::from(build_http_client(None)?),
    )
    .await
    .map_err(|e| format!("{e:?}"))?;
    let c = CachedProviderClient::Copilot(client);
    assert!(matches!(c, CachedProviderClient::Copilot(_)));
    Ok(())
}

#[test]
fn cached_provider_client_openai_variant_holds_client() -> Result<()> {
    use crate::config::Config;

    let config = Config {
        provider: "openai".to_string(),
        model: "gpt-4".to_string(),
        api_key: Some("sk-fake".to_string()),
        ..Config::default()
    };
    let client = build_openai_client(&config).map_err(|e| format!("{e:?}"))?;
    let c = CachedProviderClient::OpenAi(client);
    assert!(matches!(c, CachedProviderClient::OpenAi(_)));
    Ok(())
}

#[test]
fn cached_provider_client_ollama_variant_holds_client() -> Result<()> {
    use crate::config::Config;

    let config = Config {
        provider: "ollama".to_string(),
        model: "llama3".to_string(),
        api_key: None,
        base_url: Some("http://localhost:11434".to_string()),
        ..Config::default()
    };
    let client = build_ollama_client(&config).map_err(|e| format!("{e:?}"))?;
    let c = CachedProviderClient::Ollama(client);
    assert!(matches!(c, CachedProviderClient::Ollama(_)));
    Ok(())
}

// ========================================================================
// OpenAI route selection: base_url vs no base_url
// ========================================================================

/// WHEN an `openai` provider carries no `base_url`, THEN its client SHALL speak
/// the Responses route: the endpoint the `OpenAi` variant names.
#[test]
fn openai_without_base_url_keeps_the_responses_route() -> Result<()> {
    // -- Setup & Fixtures
    use crate::config::Config;
    use rig::providers::openai::Route;

    let config = Config {
        provider: "openai".to_string(),
        model: "gpt-4o".to_string(),
        api_key: Some("sk-fake".to_string()),
        base_url: None,
        ..Config::default()
    };

    // -- Exec
    let client = build_openai_client(&config).map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(
        client.config().completion_route(),
        Route::Responses,
        "without a base_url the completion reaches /responses, not /chat/completions"
    );
    Ok(())
}

/// WHEN an `openai` provider carries a `base_url`, THEN a completion SHALL reach
/// the Chat Completions endpoint the `OpenAiCompletions` variant names.
#[tokio::test]
async fn openai_with_base_url_sends_completions_to_the_chat_route() -> Result<()> {
    // -- Setup & Fixtures
    use crate::config::Config;
    use crate::conversation::state::provider::ProviderState;

    let server = agnt_testkit::start_server().await;
    agnt_testkit::mount_sse_response(
        &server,
        "POST",
        None,
        agnt_testkit::sse_text_body("hello from mock"),
    )
    .await;
    let config = Config {
        provider: "openai".to_string(),
        model: "mistral-7b".to_string(),
        api_key: Some("sk-fake".to_string()),
        base_url: Some(server.uri()),
        ..Config::default()
    };
    let mut state = ProviderState::new(config, None);

    // -- Exec
    let (model, _) = state
        .build_dyn_model()
        .await
        .map_err(|e| format!("{e:?}"))?;
    drive_completion(&model).await?;

    // -- Check
    let requests = agnt_testkit::received_requests(&server)
        .await
        .ok_or("the mock server should have captured the request")?;
    let request = requests
        .first()
        .ok_or("the mock server captured no request")?;
    assert_eq!(
        request.url.path(),
        "/chat/completions",
        "a base_url provider sends its completion to the Chat Completions route"
    );
    Ok(())
}

/// Drive one completion through `model` to the end of its stream, so the
/// request reaches the transport.
async fn drive_completion(model: &rig::DynModel<rig::operation::Completion>) -> Result<()> {
    use futures::StreamExt;

    let stream = model
        .stream(rig::completion::CompletionRequest::new("hello"))
        .map_err(|e| format!("completion stream: {e}"))?;
    let mut stream = std::pin::pin!(stream);
    while let Some(item) = stream.next().await {
        item.map_err(|e| format!("stream item: {e}"))?;
    }
    Ok(())
}
