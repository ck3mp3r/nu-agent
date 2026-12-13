//! The content gate: what streams at every verbosity, and what the operator
//! must raise `-v` to see.
//!
//! The lifecycle rows are always on — a standing headless log that printed
//! nothing until asked would not be a log. Only the heavy content rides the
//! gate: the result/diff body, and the result text under the settled row.

use super::*;

use crate::renderer::RenderInput;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Draw `records` through a plain renderer (unstyled rows, no spinner) whose
/// policy carries `bodies`, and answer its output.
fn draw_with_bodies(
    bodies: bool,
    verbosity: Verbosity,
    records: &[SessionRecord],
) -> Result<String> {
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            UiPolicy {
                quiet: false,
                verbosity,
                tier: tier_of(bodies),
            },
            false,
            mocha_theme(),
        );
        for record in records {
            renderer.draw(RenderInput::Record(record));
        }
        renderer.flush();
    }
    Ok(String::from_utf8(bytes)?)
}

/// The payload a settled call's result text carries, far shorter than the
/// ladder's truncation limit so every level prints it whole.
const PAYLOAD: &str = "[\"alpha\",\"beta\"]";

/// A call a settled row can draw: a plugin tool takes the verbatim body and the
/// result text, and names no builtin card.
fn payload_call() -> ToolCall {
    ToolCall::new(
        "gh__list_prs",
        agnt_runtime::tools::handler::ToolSource::Mcp,
        "{}",
    )
}

/// A settled `edit` whose outcome text is the unified diff it made.
fn diff_call() -> ToolCall {
    ToolCall::new(
        "edit",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        "{\"path\":\"src/file.txt\"}",
    )
}

const DIFF: &str = "--- a/src/file.txt\n+++ b/src/file.txt\n@@ -1 +1 @@\n-world\n+there\n";

/// The lifecycle records of one peer turn: inference, one tool, the turn end.
fn turn_records(call: ToolCall, text: &str) -> Vec<SessionRecord> {
    vec![
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
        SessionRecord::Tool(ToolRecord::Started { call: call.clone() }),
        SessionRecord::Tool(ToolRecord::Completed {
            call,
            outcome: ToolOutcome::Success {
                text: text.to_string(),
            },
            elapsed_millis: Some(5),
        }),
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 }),
    ]
}

/// WHEN the log runs at default verbosity, THEN every lifecycle row streams and
/// no result body or result text is drawn.
#[test]
fn headless_default_streams_the_lifecycle_rows_without_the_bodies() -> Result<()> {
    // -- Exec
    let out = draw_with_bodies(
        false,
        Verbosity::Normal,
        &turn_records(payload_call(), PAYLOAD),
    )?;

    // -- Check: the call line, the settled row and the turn-end row are there.
    assert!(
        out.contains("gh__list_prs"),
        "the call line must stream: {out:?}"
    );
    assert!(
        out.contains("[tool] ✓ gh__list_prs"),
        "the settled row must stream: {out:?}"
    );
    assert!(
        out.contains("✓ completed (tools="),
        "the turn-end row must stream: {out:?}"
    );

    // -- Check: the heavy content is absent.
    assert!(
        !out.contains(PAYLOAD),
        "the result text under the settled row is gated: {out:?}"
    );
    Ok(())
}

/// WHEN the log runs at default verbosity, THEN a settled `edit` draws its row
/// but no diff body.
#[test]
fn headless_default_draws_the_edit_row_without_the_diff() -> Result<()> {
    // -- Exec
    let out = draw_with_bodies(false, Verbosity::Normal, &turn_records(diff_call(), DIFF))?;

    // -- Check
    assert!(
        out.contains("[tool] ✓ edit"),
        "the settled edit row must stream: {out:?}"
    );
    for absent in ["-world", "+there", "files="] {
        assert!(
            !out.contains(absent),
            "the diff body is gated at default verbosity: {absent} in {out:?}"
        );
    }
    Ok(())
}

/// WHEN the operator raises `-v`, THEN the result text and the diff body join
/// the stream.
#[test]
fn raised_verbosity_draws_the_result_text_and_the_diff_body() -> Result<()> {
    // -- Setup & Fixtures
    let payload = draw_with_bodies(
        true,
        Verbosity::Verbose,
        &turn_records(payload_call(), PAYLOAD),
    )?;
    let diff = draw_with_bodies(true, Verbosity::Verbose, &turn_records(diff_call(), DIFF))?;

    // -- Check
    assert!(
        payload.contains(PAYLOAD),
        "the result text prints once `-v` is raised: {payload:?}"
    );
    for expected in ["-world", "+there", "files="] {
        assert!(
            diff.contains(expected),
            "the diff body prints once `-v` is raised: {expected} in {diff:?}"
        );
    }
    Ok(())
}

/// WHEN the interactive surface resolves its policy, THEN its bodies print at
/// the default verbosity: today's contract, where the result head rides the
/// settled row.
#[test]
fn interactive_policy_keeps_the_result_head_at_normal() -> Result<()> {
    // -- Exec
    let out = draw_with_bodies(
        true,
        Verbosity::Normal,
        &turn_records(payload_call(), PAYLOAD),
    )?;

    // -- Check
    assert!(
        out.contains(PAYLOAD),
        "the TTY surface prints the result head at Normal: {out:?}"
    );
    Ok(())
}

/// WHEN `-q` is given, THEN nothing prints, whatever the body gate says.
#[test]
fn quiet_suppresses_the_stream_and_the_bodies() -> Result<()> {
    // -- Setup & Fixtures: the quiet flag with the body gate open, which the
    // quiet override must still win over.
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            UiPolicy {
                quiet: true,
                verbosity: Verbosity::Quiet,
                tier: ContentTier::Bodies,
            },
            false,
            mocha_theme(),
        );
        for record in turn_records(diff_call(), DIFF) {
            renderer.draw(RenderInput::Record(&record));
        }
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(out.is_empty(), "a quiet run prints no row: {out:?}");
    Ok(())
}
