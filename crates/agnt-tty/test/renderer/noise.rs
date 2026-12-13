//! The headless noise cuts: the rail's own timing line, and a diff printed twice.

use crate::policy::{ContentTier, SurfaceKind, UiPolicy, Verbosity};
use crate::renderer::{RenderInput, StderrUiRenderer, UiRenderer};
use agnt_kernel::{
    InferenceId, InferenceRecord, SessionRecord, ToolCall, ToolOutcome, ToolRecord, ToolSource,
};
use agnt_render::{Theme, ThemeName};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the standing log's call reasons, THEN no rail timing row prints: the
/// turn's own events already carry how long the call took.
#[test]
fn standing_log_prints_no_rail_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, SurfaceKind::Standing);
        draw_reasoning(&mut renderer);
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(!out.contains("Thinking"), "no rail row: {out:?}");
    Ok(())
}

/// WHEN a painted surface's call reasons, THEN its rail row prints: the one-liner
/// is the interactive reader's own feedback.
#[test]
fn painted_surface_keeps_the_rail_row() -> Result<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, SurfaceKind::SingleTurn);
        draw_reasoning(&mut renderer);
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(out.contains("Thinking"), "the rail row: {out:?}");
    Ok(())
}

/// WHEN a completion repeats the diff its pending card already drew, THEN the
/// surface prints that diff once: the compare is the two strings it held.
#[test]
fn repeated_diff_prints_once() -> Result<()> {
    // -- Setup & Fixtures: a create the runtime plans a card for, and the same
    // text as the call's result — the shape an `edit` produces when the diff it
    // wrote is the diff it planned.
    let base = scratch_dir()?;
    let call = edit_call();
    let planned = preview_of(&call, &base)?;
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, SurfaceKind::Standing).with_cwd(&base);
        draw(&mut renderer, started(&call));
        draw(&mut renderer, completed(&call, &planned));
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert_eq!(
        out.matches("hello").count(),
        1,
        "the card's diff, not twice: {out:?}"
    );
    std::fs::remove_dir_all(&base)?;
    Ok(())
}

/// WHEN a completion carries content its card did not draw, THEN the body prints:
/// the cut drops a repeat, never a result.
#[test]
fn new_content_prints_its_body() -> Result<()> {
    // -- Setup & Fixtures
    let base = scratch_dir()?;
    let call = edit_call();
    let planned = preview_of(&call, &base)?;
    let mut bytes = Vec::new();

    // -- Exec
    {
        let mut renderer = surface(&mut bytes, SurfaceKind::Standing).with_cwd(&base);
        draw(&mut renderer, started(&call));
        draw(&mut renderer, completed(&call, "+world\n"));
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(out.contains("hello"), "the card's diff: {out:?}");
    assert!(
        out.contains("world") && !planned.contains("world"),
        "the new body prints under the card: {out:?}"
    );
    std::fs::remove_dir_all(&base)?;
    Ok(())
}

// region:    --- Test Support

/// A plain renderer (unstyled, no spinner) at one surface kind, bodies open.
fn surface(bytes: &mut Vec<u8>, kind: SurfaceKind) -> StderrUiRenderer<&mut Vec<u8>> {
    StderrUiRenderer::new(
        bytes,
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        false,
        Theme::from(&ThemeName::CatppuccinMocha.resolve()),
    )
    .with_surface_kind(kind)
}

/// Draw one record through `renderer`.
fn draw<R: UiRenderer>(renderer: &mut R, record: SessionRecord) {
    renderer.draw(RenderInput::Record(&record));
}

/// Draw a call that reasoned: one thinking delta, then the settle.
fn draw_reasoning<R: UiRenderer>(renderer: &mut R) {
    for record in [
        SessionRecord::Inference(InferenceRecord::ReasoningChunk {
            inference: InferenceId::mint(),
            delta: "weighing it".to_string(),
            aggregated: "weighing it".to_string(),
        }),
        SessionRecord::Inference(InferenceRecord::ReasoningSettled {
            inference: InferenceId::mint(),
            thinking: Some("weighing it".to_string()),
            redacted: false,
            elapsed_millis: Some(1200),
        }),
    ] {
        draw(renderer, record);
    }
}

/// A scratch directory this test owns.
fn scratch_dir() -> Result<std::path::PathBuf> {
    let base = std::env::temp_dir().join(format!("agnt-tty-noise-{}", std::process::id()));
    std::fs::create_dir_all(&base)?;
    Ok(base)
}

/// An `edit` that creates a file, so the runtime plans a diff for its card.
fn edit_call() -> ToolCall {
    ToolCall::new(
        "edit",
        ToolSource::Builtin,
        r#"{"path":"dup.txt","operation":{"type":"create","content":"hello\n"}}"#,
    )
}

/// The content the runtime plans for the call's card.
fn preview_of(call: &ToolCall, cwd: &std::path::Path) -> Result<String> {
    agnt_runtime::tools::handler::pre_authorize_from_call_arguments(
        call.name.0.as_str(),
        &call.arguments,
        cwd,
    )
    .and_then(|output| output.preview)
    .ok_or_else(|| "the call plans a card".into())
}

/// The call dispatched.
fn started(call: &ToolCall) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started { call: call.clone() })
}

/// The call settled with `text` as its result face.
fn completed(call: &ToolCall, text: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call: call.clone(),
        outcome: ToolOutcome::Success {
            text: text.to_string(),
        },
        elapsed_millis: Some(5),
    })
}

// endregion: --- Test Support
