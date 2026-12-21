//! OpenAI route selection: the route rides the client config, set at build time.

use super::*;

// ========================================================================
// OpenAI route selection: base_url vs no base_url
// ========================================================================

/// WHEN an `openai` provider carries no `base_url`, THEN its client SHALL speak
/// the Responses route.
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
/// the Chat Completions endpoint.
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

/// IF `ensure_client_cached` runs for the `openai` provider, THEN the cache
/// holds the one `OpenAi` client, with or without a `base_url`.
#[tokio::test]
async fn ensure_client_cached_openai_holds_the_openai_client_for_both_base_url_settings()
-> Result<()> {
    // -- Setup & Fixtures
    use crate::config::Config;
    use crate::conversation::state::provider::ProviderState;

    for base_url in [None, Some("http://localhost:8080/v1".to_string())] {
        let config = Config {
            provider: "openai".to_string(),
            model: "gpt-4o".to_string(),
            api_key: Some("sk-fake".to_string()),
            base_url: base_url.clone(),
            ..Config::default()
        };
        let mut state = ProviderState::new(config, None);

        // -- Exec
        let (model, wire_vendor) = state
            .build_dyn_model()
            .await
            .map_err(|e| format!("base_url={base_url:?}: {e:?}"))?;

        // -- Check
        assert_eq!(
            model.name(),
            "openai",
            "base_url={base_url:?} must build from the openai client"
        );
        assert_eq!(
            wire_vendor.as_deref(),
            Some("openai"),
            "base_url={base_url:?} must report the openai wire"
        );
    }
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
