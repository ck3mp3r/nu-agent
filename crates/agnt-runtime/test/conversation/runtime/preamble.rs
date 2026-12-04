use super::harness::*;
use super::*;
use crate::protocol::contracts::CoreRuntime;
use crate::types::Message;
use rig::test_utils::{MockCompletionModel, MockStreamEvent};

// ========================================================================
// Structured messages tests
// ========================================================================

#[test]
fn build_system_preamble_joins_non_empty_parts() -> Result<()> {
    let result = super::super::build_system_preamble(
        None,
        Some("preamble text"),
        None,
        Some("agents chain"),
        Some("available skills"),
    );

    assert!(result.is_some());
    let text = result.ok_or("build_system_preamble should yield a Some")?;
    assert!(text.contains("preamble text"));
    assert!(text.contains("agents chain"));
    assert!(text.contains("available skills"));
    Ok(())
}

#[test]
fn build_system_preamble_includes_cwd_first() -> Result<()> {
    let result = super::super::build_system_preamble(
        Some("Working directory: /tmp/project"),
        Some("config preamble"),
        None,
        None,
        None,
    );

    assert!(result.is_some());
    let text = result.ok_or("build_system_preamble should yield a Some")?;
    assert!(text.contains("Working directory: /tmp/project"));

    // cwd must be the first part the LLM sees
    let cwd_pos = text
        .find("Working directory: /tmp/project")
        .ok_or("cwd marker missing")?;
    let config_pos = text
        .find("config preamble")
        .ok_or("config preamble missing")?;
    assert!(
        cwd_pos < config_pos,
        "cwd should come before config preamble"
    );
    Ok(())
}

#[test]
fn build_system_preamble_returns_none_when_all_empty() {
    let result = super::super::build_system_preamble(None, None, None, None, None);
    assert!(result.is_none());
}

#[test]
fn build_system_preamble_handles_partial_inputs() -> Result<()> {
    let result =
        super::super::build_system_preamble(None, Some("preamble"), None, Some("agents"), None);

    assert!(result.is_some());
    let text = result.ok_or("build_system_preamble should yield a Some")?;
    assert!(text.contains("preamble"));
    assert!(text.contains("agents"));
    Ok(())
}

#[test]
fn build_system_preamble_includes_persona_in_correct_position() -> Result<()> {
    let result = super::super::build_system_preamble(
        None,
        Some("config preamble"),
        Some("agent persona"),
        Some("agents chain"),
        Some("available skills"),
    );

    assert!(result.is_some());
    let text = result.ok_or("build_system_preamble should yield a Some")?;

    // Verify all parts are present
    assert!(text.contains("config preamble"));
    assert!(text.contains("agent persona"));
    assert!(text.contains("agents chain"));
    assert!(text.contains("available skills"));

    // Verify persona appears between config preamble and the agents chain
    let config_pos = text
        .find("config preamble")
        .ok_or("config preamble missing")?;
    let persona_pos = text.find("agent persona").ok_or("agent persona missing")?;
    let agents_pos = text.find("agents chain").ok_or("agents chain missing")?;

    assert!(
        config_pos < persona_pos,
        "config preamble should come before persona"
    );
    assert!(
        persona_pos < agents_pos,
        "persona should come before the agents chain"
    );
    Ok(())
}

#[test]
fn build_system_preamble_persona_only() -> Result<()> {
    let result = super::super::build_system_preamble(None, None, Some("persona only"), None, None);

    assert!(result.is_some());
    let text = result.ok_or("build_system_preamble should yield a Some")?;
    assert_eq!(text, "persona only");
    Ok(())
}

// ========================================================================
// Turn-context tests
// ========================================================================

/// WHEN a turn carries per-turn context, THE system preamble SHALL NOT contain
/// any part of it: the context rides the turn's user message, so the system
/// block's bytes hold from turn to turn and the provider's prefix cache
/// survives.
#[tokio::test]
async fn test_conversation_runtime_support_preamble_excludes_context() -> Result<()> {
    // -- Setup & Fixtures
    let marker = "PER-TURN-CONTEXT-MARKER-7f3a";
    let model = text_model("answered with context");
    let spy = model.clone();
    let mut fixture = make_runtime(model)?;

    // -- Exec
    expect_completed(
        fixture
            .runtime
            .execute_turn(
                "hi".to_string(),
                Some(marker.to_string()),
                Span::test_data(),
                None,
            )
            .await,
    )?;

    // -- Check
    let requests = spy.requests();
    let request = requests.first().ok_or("the turn must reach the model")?;
    let system = request
        .chat_history
        .iter()
        .find_map(|message| match &**message {
            Message::System { content } => Some(content.clone()),
            _ => None,
        })
        .ok_or("the turn must send a system preamble")?;
    assert!(
        !system.contains(marker),
        "the system preamble must not carry the turn's context; got: {system}"
    );
    Ok(())
}

/// WHILE the session's fixed inputs stay the same, THE composed system preamble
/// SHALL hold byte-identical from turn to turn, whatever context each turn
/// carries.
#[tokio::test]
async fn test_conversation_runtime_support_preamble_bytes_hold_across_contexts() -> Result<()> {
    // -- Setup & Fixtures
    let turns = (0..4).map(|index| {
        vec![
            MockStreamEvent::Text(format!("reply-{index}")),
            MockStreamEvent::final_response_with_default_usage(),
        ]
    });
    let model = MockCompletionModel::from_stream_turns(turns);
    let spy = model.clone();
    let mut fixture = make_runtime(model)?;

    // -- Exec
    for context in ["first turn context", "second turn context"] {
        expect_completed(
            fixture
                .runtime
                .execute_turn(
                    "hi".to_string(),
                    Some(context.to_string()),
                    Span::test_data(),
                    None,
                )
                .await,
        )?;
    }

    // -- Check
    let requests = spy.requests();
    let preambles: Vec<String> = requests
        .iter()
        .map(|request| {
            request
                .chat_history
                .iter()
                .find_map(|message| match &**message {
                    Message::System { content } => Some(content.clone()),
                    _ => None,
                })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("every turn must send a system preamble")?;
    assert_eq!(
        preambles.len(),
        2,
        "the two turns must each reach the model; got {preambles:?}"
    );
    assert_eq!(
        preambles[0], preambles[1],
        "the system preamble must hold byte-identical across turns"
    );
    Ok(())
}
