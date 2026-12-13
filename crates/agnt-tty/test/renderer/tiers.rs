//! The tier matrix on the painted surface: each rung against each kind of
//! content, and the answer that no rung withholds.

use crate::policy::{ContentTier, SurfaceKind, UiPolicy, Verbosity};
use crate::renderer::{RenderInput, StderrUiRenderer, UiRenderer};
use agnt_kernel::bus::NarrationEvent;
use agnt_kernel::{
    InferenceId, InferenceRecord, SessionRecord, ToolCall, ToolOutcome, ToolRecord, ToolSource,
    TurnRecord, Usage,
};
use agnt_render::{Theme, ThemeName};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the tier carries the signals alone, THEN the log shows the answer whole
/// and no call row, no token row, and no body.
#[test]
fn text_tier_signals_shows_the_answer_and_no_calls() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, ContentTier::Signals, SurfaceKind::Standing);
        narrate(
            &mut renderer,
            NarrationEvent::InferenceChunk {
                inference: InferenceId::mint(),
                delta: "the whole answer".to_string(),
                aggregated: "the whole answer".to_string(),
            },
        );
        draw(
            &mut renderer,
            SessionRecord::Inference(InferenceRecord::Completed {
                usage: usage(2, 1, Some(3), None),
            }),
        );
        draw(&mut renderer, tool_started());
        draw(&mut renderer, tool_completed("the-result-body"));
        draw(
            &mut renderer,
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 9 }),
        );
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(out.contains("the whole answer"), "the answer: {out:?}");
    assert!(!out.contains("[tool]"), "no call row: {out:?}");
    assert!(!out.contains("tokens"), "no token row: {out:?}");
    assert!(!out.contains("the-result-body"), "no body: {out:?}");
    assert!(out.contains("completed"), "the turn-end row: {out:?}");
    Ok(())
}

/// WHEN the tier carries the calls, THEN the log adds the call rows with no body
/// and one summed token row at the turn's end.
#[test]
fn text_tier_calls_adds_the_calls_and_the_turn_total() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, ContentTier::Calls, SurfaceKind::Standing);
        draw(&mut renderer, tool_started());
        draw(&mut renderer, tool_completed("the-result-body"));
        draw(
            &mut renderer,
            SessionRecord::Inference(InferenceRecord::Completed {
                usage: usage(2, 1, Some(3), None),
            }),
        );
        draw(
            &mut renderer,
            SessionRecord::Inference(InferenceRecord::Completed {
                usage: usage(4, 2, Some(6), None),
            }),
        );
        draw(
            &mut renderer,
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 9 }),
        );
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(out.contains("[tool]"), "the call rows: {out:?}");
    assert!(
        !out.contains("the-result-body"),
        "no body below the bodies rung: {out:?}"
    );
    assert_eq!(
        out.lines().filter(|line| line.contains("tokens")).count(),
        1,
        "one token row per turn: {out:?}"
    );
    assert!(
        out.contains("9 tokens (6 in + 3 out)"),
        "the turn's sum: {out:?}"
    );
    Ok(())
}

/// WHEN the tier carries the bodies, THEN the result body joins the settled row.
#[test]
fn text_tier_bodies_shows_the_result_body() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, ContentTier::Bodies, SurfaceKind::Standing);
        draw(&mut renderer, tool_completed("the-result-body"));
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(
        out.contains("the-result-body"),
        "the body, under its row: {out:?}"
    );
    Ok(())
}

/// WHEN a painted surface keeps the per-call row, THEN the call's own line prints
/// and the turn's end adds no sum: the landed rows are unchanged.
#[test]
fn text_token_rows_per_call_keeps_the_landed_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, ContentTier::Bodies, SurfaceKind::SingleTurn);
        narrate(
            &mut renderer,
            NarrationEvent::InferenceChunk {
                inference: InferenceId::mint(),
                delta: "the answer".to_string(),
                aggregated: "the answer".to_string(),
            },
        );
        draw(
            &mut renderer,
            SessionRecord::Inference(InferenceRecord::Completed {
                usage: usage(2, 1, Some(3), None),
            }),
        );
        draw(
            &mut renderer,
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 9 }),
        );
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert_eq!(
        out.lines().filter(|line| line.contains("tokens")).count(),
        1,
        "one row per call, and none at the turn's end: {out:?}"
    );
    assert!(
        out.contains("3 tokens (2 in + 1 out)"),
        "the call's own row: {out:?}"
    );
    Ok(())
}

// region:    --- Test Support

/// A plain renderer (unstyled, no spinner) at one tier and surface kind.
fn surface(
    bytes: &mut Vec<u8>,
    tier: ContentTier,
    kind: SurfaceKind,
) -> StderrUiRenderer<&mut Vec<u8>> {
    StderrUiRenderer::new(
        bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier,
        },
        false,
        mocha_theme(),
    )
    .with_surface_kind(kind)
}

/// Draw one record through `renderer`.
fn draw<R: UiRenderer>(renderer: &mut R, record: SessionRecord) {
    renderer.draw(RenderInput::Record(&record));
}

/// Draw one narration datum through `renderer`.
fn narrate<R: UiRenderer>(renderer: &mut R, event: NarrationEvent) {
    renderer.draw(RenderInput::Narration(&event));
}

/// One call's usage, at the counts the fixture needs.
fn usage(input: u64, output: u64, total: Option<u64>, thinking: Option<u64>) -> Usage {
    Usage {
        input_tokens: input,
        output_tokens: output,
        total_tokens: total,
        reasoning_tokens: thinking,
        cost: None,
        cost_complete: false,
    }
}

/// A dispatched call.
fn tool_started() -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started {
        call: ToolCall::new("edit", ToolSource::Builtin, "{}"),
    })
}

/// A settled call whose result carries `body`.
fn tool_completed(body: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call: ToolCall::new("edit", ToolSource::Builtin, "{}"),
        outcome: ToolOutcome::Success {
            text: body.to_string(),
        },
        elapsed_millis: Some(5),
    })
}

/// The theme a renderer paints with here: the resolved default the CLI passes.
fn mocha_theme() -> Theme {
    Theme::from(&ThemeName::CatppuccinMocha.resolve())
}

// endregion: --- Test Support
