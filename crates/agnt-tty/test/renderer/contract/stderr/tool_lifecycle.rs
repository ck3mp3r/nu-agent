use super::*;

use agnt_kernel::{ErrorRecord, ToolErrorKind};

#[test]
fn default_tool_lifecycle_is_single_completion_line_with_result_block()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        true,
        mocha_theme(),
    );

    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
    );
    draw(
        &mut renderer,
        SessionRecord::Tool(ToolRecord::Started {
            call: ToolCall::new(
                "gh__list_prs",
                agnt_runtime::tools::handler::ToolSource::Mcp,
                "{}",
            ),
        }),
    );
    draw(
        &mut renderer,
        SessionRecord::Tool(ToolRecord::Completed {
            call: ToolCall::new(
                "gh__list_prs",
                agnt_runtime::tools::handler::ToolSource::Mcp,
                "{}",
            ),
            outcome: ToolOutcome::Success {
                text: "[]".to_string(),
            },
            elapsed_millis: Some(9),
        }),
    );
    renderer.flush();

    let stderr_out = strip_ansi(&String::from_utf8(stderr_bytes)?);
    assert!(
        stderr_out.contains("  ⚙ ✓ gh__list_prs"),
        "got {stderr_out:?}"
    );
    assert!(stderr_out.contains("⏱ 9ms"), "got {stderr_out:?}");
    assert!(stderr_out.contains("→ {}"), "got {stderr_out:?}");
    assert!(stderr_out.contains("\n[]"));
    assert!(!stderr_out.contains("tool gh__list_prs"));
    Ok(())
}

#[test]
fn default_tool_lifecycle_prints_non_empty_payloads()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    for payload in ["[]", "{}", "null", ""] {
        let mut stderr_bytes = Vec::<u8>::new();
        let mut renderer = StderrUiRenderer::new(
            &mut stderr_bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            true,
            mocha_theme(),
        );

        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started {
                call: ToolCall::new(
                    "gh__list_prs",
                    agnt_runtime::tools::handler::ToolSource::Mcp,
                    "{}",
                ),
            }),
        );
        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Completed {
                call: ToolCall::new(
                    "gh__list_prs",
                    agnt_runtime::tools::handler::ToolSource::Mcp,
                    "{}",
                ),
                outcome: ToolOutcome::Success {
                    text: payload.to_string(),
                },
                elapsed_millis: Some(5),
            }),
        );
        renderer.flush();

        let stderr_out = strip_ansi(&String::from_utf8(stderr_bytes)?);
        assert!(
            stderr_out.contains("  ⚙ ✓ gh__list_prs"),
            "got {stderr_out:?}"
        );
        if payload.is_empty() {
            assert!(!stderr_out.contains("\n[]"));
            assert!(!stderr_out.contains("\n{}"));
            assert!(!stderr_out.contains("\nnull"));
        } else {
            assert!(stderr_out.contains(&format!("\n{payload}")));
        }
    }
    Ok(())
}

/// WHEN a call settles without a result, THE very-verbose completion row SHALL
/// print the kind and the sentence the error record states, for both the failed
/// and the cancelled variant.
#[test]
fn very_verbose_tool_settle_prints_the_error_kind_and_message()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures: the two non-success variants, each with its own kind
    // and sentence.
    let cases = [
        (
            ToolOutcome::Failed {
                text: "the plugin did not evaluate: boom".to_string(),
                error: ErrorRecord {
                    kind: ToolErrorKind::Other,
                    message: "the plugin did not evaluate: boom".to_string(),
                    details: None,
                },
            },
            "kind=other message=the plugin did not evaluate: boom",
        ),
        (
            ToolOutcome::Cancelled {
                text: String::new(),
                error: ErrorRecord {
                    kind: ToolErrorKind::Denied,
                    message: "Permission denied by policy".to_string(),
                    details: None,
                },
            },
            "kind=denied message=Permission denied by policy",
        ),
    ];

    // -- Exec & Check
    for (outcome, expected) in cases {
        let mut stderr_bytes = Vec::<u8>::new();
        let mut renderer = StderrUiRenderer::new(
            &mut stderr_bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::VeryVerbose,
                tier: ContentTier::Bodies,
            },
            true,
            mocha_theme(),
        );
        let call = ToolCall::new(
            "render_mermaid",
            agnt_runtime::tools::handler::ToolSource::Closure,
            "{}",
        );

        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        );
        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome,
                elapsed_millis: Some(5),
            }),
        );
        renderer.flush();

        let stderr_out = strip_ansi(&String::from_utf8(stderr_bytes)?);
        assert!(
            stderr_out.contains("  ⚙ ")
                && stderr_out.contains("render_mermaid")
                && stderr_out.contains(expected),
            "got {stderr_out:?}"
        );
    }
    Ok(())
}

/// WHEN a settled call row paints with colors on, THEN its gutter and status cell
/// SHALL carry the pane's base: the head is a cell of the row, never text beside it.
#[test]
fn the_settled_call_row_paints_its_head_on_the_base()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let theme = mocha_theme();
    let band = format!("48;2;{};{};{}", theme.base.r, theme.base.g, theme.base.b);
    let call = ToolCall::new(
        "gh__list_prs",
        agnt_runtime::tools::handler::ToolSource::Mcp,
        "{}",
    );
    let mut bytes = Vec::<u8>::new();

    // -- Exec
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            true,
            theme,
        );
        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Completed {
                call,
                outcome: ToolOutcome::Success {
                    text: "[]".to_string(),
                },
                elapsed_millis: Some(9),
            }),
        );
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    let row = out
        .lines()
        .find(|line| strip_ansi(line).contains("gh__list_prs"))
        .ok_or("the call row")?;
    let head_escape = row.split('m').next().unwrap_or_default();
    assert!(
        head_escape.contains(&band),
        "the head paints the pane's base: {row:?}"
    );
    Ok(())
}

/// WHEN the renderer folds a failed `edit`, THEN the completion row shows the
/// cross with the failure sentence, and no diff card is drawn: the sentence is
/// prose, not a diff, and it is neither a JSON envelope nor a stats row.
#[test]
fn failed_edit_shows_the_cross_and_the_sentence_with_no_card()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let sentence = "edit no change: search string not found in 'src/file.txt'";
    let mut stderr_bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(
        &mut stderr_bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        true,
        mocha_theme(),
    );
    let call = ToolCall::new(
        "edit",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        "{\"path\":\"src/file.txt\"}",
    );

    // -- Exec
    draw(
        &mut renderer,
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
    );
    draw(
        &mut renderer,
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Failed {
                text: sentence.to_string(),
                error: ErrorRecord {
                    kind: ToolErrorKind::InvalidArgs,
                    message: sentence.to_string(),
                    details: None,
                },
            },
            elapsed_millis: Some(3),
        }),
    );
    renderer.flush();

    // -- Check
    let stderr_out = strip_ansi(&String::from_utf8(stderr_bytes)?);
    assert!(
        stderr_out.contains("  ⚙ ✕ edit"),
        "the failed edit must draw the cross row, got {stderr_out:?}"
    );
    assert!(
        stderr_out.contains(sentence),
        "the row must carry the failure sentence, got {stderr_out:?}"
    );
    assert!(
        !stderr_out.contains("files="),
        "a failed edit must draw no stats row, got {stderr_out:?}"
    );
    assert!(
        !stderr_out.contains("\"diff\""),
        "no JSON envelope may reach the terminal, got {stderr_out:?}"
    );
    Ok(())
}
