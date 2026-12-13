//! Tool display and token-usage lines.

use super::*;

#[test]
fn tool_display_renders_diff_with_stats() -> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        mocha_theme(),
    );
    // The result the `edit` handler returns: the diff it made and its
    // counters. The renderer derives every row from it.
    let result = concat!(
        "{\"path\":\"test.rs\",\"diff\":\"+added\\n-removed\\nunchanged\",",
        "\"stats\":{\"files_changed\":2,\"insertions\":3,\"deletions\":1}}"
    );
    draw(
        &mut renderer,
        SessionRecord::Tool(ToolRecord::Completed {
            call: ToolCall::new(
                "edit",
                agnt_runtime::tools::handler::ToolSource::Unknown,
                r#"{"path":"test.rs"}"#,
            ),
            outcome: ToolOutcome::Success {
                text: result.to_string(),
            },
            elapsed_millis: Some(5),
        }),
    );
    renderer.flush();
    let stderr_out = String::from_utf8(stderr_bytes)?;
    // The row is the shared `format_stats_line` output, the one the TUI's card
    // prints too: the record's own counters, in the shared shape.
    assert!(stderr_out.contains("files=2 +3 -1"), "got {stderr_out:?}");
    Ok(())
}

#[test]
fn llm_end_prints_token_usage() -> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        mocha_theme(),
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
    );
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "hi".to_string(),
            aggregated: "hi".to_string(),
        },
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: Usage {
                input_tokens: 80,
                output_tokens: 20,
                total_tokens: Some(100),
                reasoning_tokens: None,
                cost: None,
                cost_complete: false,
            },
        }),
    );
    renderer.flush();
    let stderr_out = String::from_utf8(stderr_bytes)?;
    assert!(stderr_out.contains("100 tokens"));
    assert!(stderr_out.contains("80 in + 20 out"));
    Ok(())
}

/// WHEN a call reports reasoning tokens, THE usage line SHOWS them beside the
/// input and output counts.
#[test]
fn llm_end_prints_reported_reasoning_tokens() -> core::result::Result<(), Box<dyn std::error::Error>>
{
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        mocha_theme(),
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
    );
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "hi".to_string(),
            aggregated: "hi".to_string(),
        },
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: Usage {
                input_tokens: 80,
                output_tokens: 20,
                total_tokens: Some(100),
                reasoning_tokens: Some(12),
                cost: None,
                cost_complete: false,
            },
        }),
    );
    renderer.flush();
    let stderr_out = String::from_utf8(stderr_bytes)?;
    assert!(
        stderr_out.contains("+ 12 thinking"),
        "the usage line must show the reported reasoning count: {stderr_out:?}"
    );
    Ok(())
}

/// WHEN a call reports no reasoning count, THE usage line SHOWS none: an absent
/// count is never rendered as an invented zero.
#[test]
fn llm_end_omits_absent_reasoning_tokens() -> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        mocha_theme(),
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
    );
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "hi".to_string(),
            aggregated: "hi".to_string(),
        },
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Completed {
            usage: Usage {
                input_tokens: 80,
                output_tokens: 20,
                total_tokens: Some(100),
                reasoning_tokens: None,
                cost: None,
                cost_complete: false,
            },
        }),
    );
    renderer.flush();
    let stderr_out = String::from_utf8(stderr_bytes)?;
    assert!(
        !stderr_out.contains("thinking"),
        "an absent count must stay absent: {stderr_out:?}"
    );
    Ok(())
}

/// WHEN a call reasons without a tty, THEN the settled one-liner is the only row:
/// no live rail is painted without the spinner's cadence, and nothing is
/// repeated when the block settles.
#[test]
fn reasoning_records_render_one_settled_row_without_a_tty()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        mocha_theme(),
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference: InferenceId::mint(),
            delta: "step".to_string(),
            aggregated: "step".to_string(),
        }),
    );
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: InferenceId::mint(),
            thinking: Some("step".to_string()),
            redacted: false,
            elapsed_millis: Some(1_200),
        }),
    );
    renderer.flush();
    let stderr_out = String::from_utf8(stderr_bytes)?;
    assert_eq!(stderr_out, "Thinking · 1.2s\n");
    Ok(())
}
