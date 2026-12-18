//! Session-context gate tests for `AgentRuntime`'s switches.
//!
//! A switch resolves the target config, applies the fit gate, and marks the
//! shared model stale. None of that asks a provider for a client, so the gate is
//! decided here without touching a transport.
//!
//! The one switch path that does build a model — the model's next use — is
//! covered by `switch_compaction`, which is integration-gated for that reason.

use super::harness::*;
use super::switch_support::*;
use super::*;
use crate::conversation::compaction::compactor::resolve_model_spec;
use crate::protocol::contracts::CoreRuntime;
use crate::protocol::model_switching::ModelSwitching;

/// A persona whose front matter selects `ollama/small` and sets a temperature.
const SMALL_PERSONA: &str = r#"---
name: small-agent
model: ollama/small
temperature: 0.3
---
You are the small-context agent.
"#;

/// The session's stored conversation and its id, seeded with one message of
/// `chars` characters.
async fn seeded(
    fixture: &RuntimeFixture,
    chars: usize,
) -> Result<(String, Vec<crate::types::Message>)> {
    let session_id = fixture
        .runtime
        .final_session_id
        .clone()
        .ok_or("the fixture must carry a session id")?;
    let messages = seed_session(fixture.runtime.session.inner_memory(), &session_id, chars).await?;
    Ok((session_id, messages))
}

/// WHEN the session's next request is at or over the target model's window,
/// THEN THE switch SHALL fail with the actionable message and leave the config
/// on the previous model.
///
/// The meter holds no count at all here: the gate counts the session's store, so
/// a reset meter is no reason to let the switch through.
#[tokio::test]
async fn switch_model_blocks_a_model_the_next_request_does_not_fit() -> Result<()> {
    // -- Setup & Fixtures: ~1_143 tokens of stored conversation against a
    // 1_000-token window, with the meter holding no count.
    let mut fixture = fixture_with_two_limits()?;
    let (_, messages) = seeded(&fixture, 4_000).await?;
    let tokens = request_tokens_of(&messages);
    assert!(
        tokens >= 1_000,
        "the fixture must seed a request over the window; got {tokens}"
    );

    // -- Exec
    let error = fixture
        .runtime
        .switch_model("ollama/small")
        .await
        .err()
        .ok_or("a switch the session does not fit must fail")?;

    // -- Check
    assert_eq!(
        error,
        format!(
            "cannot switch to 'ollama/small': the session's next request is about {tokens} \
             tokens and the model's context window is 1000 tokens; compact the session first \
             (/compact)"
        )
    );
    assert_eq!(
        fixture.runtime.provider_name(),
        "mock",
        "a blocked switch must leave the previous provider in place"
    );
    assert_eq!(
        fixture.runtime.model(),
        "mock-model",
        "a blocked switch must leave the previous model in place"
    );
    Ok(())
}

/// WHEN the session's next request fits the target model's window, THEN THE
/// switch SHALL succeed and change the model.
#[tokio::test]
async fn switch_model_allows_a_model_the_next_request_fits() -> Result<()> {
    // -- Setup & Fixtures: ~286 tokens of stored conversation against a
    // 1_000-token window.
    let mut fixture = fixture_with_two_limits()?;
    seeded(&fixture, 1_000).await?;

    // -- Exec
    let (identity, _) = fixture
        .runtime
        .switch_model("ollama/small")
        .await
        .map_err(|e| format!("a switch the session fits must succeed: {e}"))?;

    // -- Check
    assert_eq!(identity, "ollama/small");
    assert_eq!(fixture.runtime.model(), "small");
    Ok(())
}

/// WHEN the last completion reported a count over the target's window but the
/// session's store is empty, THEN THE switch SHALL succeed: a single
/// completion's usage is not the fit input.
#[tokio::test]
async fn switch_model_ignores_the_last_completion_usage() -> Result<()> {
    // -- Setup & Fixtures: 5_000 consumed against a 1_000-token window, and a
    // session that holds no conversation at all.
    let mut fixture = fixture_with_two_limits()?;
    set_consumed(&fixture, Some(5_000));

    // -- Exec
    let (identity, _) = fixture
        .runtime
        .switch_model("ollama/small")
        .await
        .map_err(|e| format!("a count from an earlier request must not block the switch: {e}"))?;

    // -- Check
    assert_eq!(identity, "ollama/small");
    assert_eq!(fixture.runtime.model(), "small");
    Ok(())
}

/// WHEN the session's next-request size cannot be counted, THEN THE switch SHALL
/// be refused: an unknown size never reads as a fit.
#[tokio::test]
async fn switch_model_refuses_a_switch_whose_request_cannot_be_counted() -> Result<()> {
    // -- Setup & Fixtures: a runtime with no session, so no store to count.
    let mut fixture = fixture_with_two_limits()?;
    fixture.runtime.final_session_id = None;

    // -- Exec
    let error = fixture
        .runtime
        .switch_model("ollama/small")
        .await
        .err()
        .ok_or("a switch whose request size is unknown must be refused")?;

    // -- Check
    assert_eq!(
        error,
        "cannot switch to 'ollama/small': the session's next request size is unknown, so the \
         model's 1000-token context window cannot be checked"
    );
    assert_eq!(
        fixture.runtime.model(),
        "mock-model",
        "a refused switch must leave the previous model in place"
    );
    Ok(())
}

/// WHEN the session's next request is over a persona model's window, THEN THE
/// persona's model SHALL be rolled back, its other settings SHALL still apply,
/// and the switch SHALL NOT fail.
#[tokio::test]
async fn switch_agent_skips_the_model_rewrite_when_the_request_does_not_fit() -> Result<()> {
    // -- Setup & Fixtures: ~1_143 tokens of stored conversation against a
    // 1_000-token window, with the meter holding no count.
    let mut fixture = fixture_with_two_limits()?;
    fixture.write_persona("small-agent", SMALL_PERSONA)?;
    let (_, messages) = seeded(&fixture, 4_000).await?;
    assert!(
        request_tokens_of(&messages) >= 1_000,
        "the fixture must seed a request over the persona model's window"
    );

    // -- Exec
    let identity = fixture
        .runtime
        .switch_agent("small-agent")
        .await
        .map_err(|e| format!("a blocked persona model must not fail the switch: {e}"))?;

    // -- Check
    assert_eq!(identity, "small-agent");
    assert_eq!(
        fixture.runtime.model(),
        "mock-model",
        "a blocked persona model must leave the previous model in place"
    );
    assert!(
        !fixture.runtime.dyn_model.is_pending(),
        "a rolled-back override must leave the shared model as it was"
    );
    assert_eq!(
        fixture.runtime.provider.provider_config().temperature,
        Some(0.3),
        "the persona's other settings must still apply"
    );
    Ok(())
}

/// WHEN the session's next-request size cannot be counted, THEN THE persona's
/// model SHALL be rolled back and its other settings SHALL still apply.
#[tokio::test]
async fn switch_agent_skips_the_model_rewrite_when_the_request_cannot_be_counted() -> Result<()> {
    // -- Setup & Fixtures: no session, so no store to count.
    let mut fixture = fixture_with_two_limits()?;
    fixture.write_persona("small-agent", SMALL_PERSONA)?;
    fixture.runtime.final_session_id = None;

    // -- Exec
    fixture
        .runtime
        .switch_agent("small-agent")
        .await
        .map_err(|e| format!("an uncountable request must not fail the switch: {e}"))?;

    // -- Check
    assert_eq!(
        fixture.runtime.model(),
        "mock-model",
        "an uncountable request must leave the previous model in place"
    );
    assert_eq!(
        fixture.runtime.provider.provider_config().temperature,
        Some(0.3),
        "the persona's other settings must still apply"
    );
    Ok(())
}

/// WHEN a persona model is refused for the session's size, THEN the first
/// post-switch turn SHALL NOT schedule an auto-compaction side call and SHALL
/// NOT splice the session's store.
#[tokio::test]
async fn a_refused_persona_model_leaves_the_post_switch_turn_unspliced() -> Result<()> {
    // -- Setup & Fixtures: a stored conversation over the persona model's
    // 1_000-token window, with the meter holding no count, and a baseline
    // planning spec the session fits — so the switch is the only thing that
    // could move the turn onto a window it does not fit.
    let temp_dir = tempfile::tempdir()?;
    let mut runtime = assemble_for_switch(
        MockBuildProvider::new(text_model("post-switch reply")),
        text_model("unused"),
        &temp_dir,
    )?;
    write_persona_at(temp_dir.path(), "small-agent", SMALL_PERSONA)?;
    let session_id = runtime
        .final_session_id
        .clone()
        .ok_or("the fixture must carry a session id")?;
    runtime.compaction.set_spec(resolve_model_spec(
        "openai",
        "gpt-4o",
        Some(200_000),
        Some(1_024),
        Some(200_000),
    ));
    let seeded_messages = seed_session(runtime.session.inner_memory(), &session_id, 4_000).await?;
    assert!(
        request_tokens_of(&seeded_messages) >= 1_000,
        "the fixture must seed a request over the persona model's window"
    );
    let mut rx = runtime.bus_handle().lifecycle().subscribe();

    // -- Exec
    runtime
        .switch_agent("small-agent")
        .await
        .map_err(|e| format!("the persona switch itself must succeed: {e}"))?;
    expect_completed(
        runtime
            .execute_turn("carry on".to_string(), None, Span::test_data(), None)
            .await,
    )?;

    // -- Check: the turn ran on the window the session fits, and the store still
    // holds the conversation the session came with.
    assert_eq!(
        runtime.model(),
        "mock-model",
        "the refused override must leave the session on its own model, so the turn's \
         window is the one that fits"
    );
    let mut started = Vec::new();
    while let Ok(event) = rx.try_recv() {
        if matches!(event, crate::bus::LifecycleEvent::CompactionStarted { .. }) {
            started.push(event);
        }
    }
    assert!(
        started.is_empty(),
        "the first post-switch turn must schedule no auto-compaction side call; got {started:?}"
    );
    let stored = stored_messages(runtime.session.inner_memory(), &session_id).await?;
    assert_eq!(
        stored.len(),
        seeded_messages.len() + 2,
        "the store must hold the seeded conversation plus the turn's pair; a splice \
         would have rewritten it"
    );
    assert_eq!(
        stored.first().map(|message| format!("{message:?}")),
        seeded_messages
            .first()
            .map(|message| format!("{message:?}")),
        "the seeded entry must survive the post-switch turn"
    );
    Ok(())
}
