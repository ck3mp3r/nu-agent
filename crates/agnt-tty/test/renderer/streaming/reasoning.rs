//! The thinking rail and the tool rows: the shared glyphs, the shared call
//! projection, and the settled one-liner.

use super::*;

use agnt_render::transcript::entry::ReasoningEntry;
use agnt_render::transcript::renderer::ItemStatus;

use crate::view::TtyView;

fn renderer(sink: &SharedSink, stderr_is_tty: bool) -> StderrUiRenderer<SharedSink> {
    StderrUiRenderer::new(
        sink.clone(),
        UiPolicy {
            quiet: false,
            verbosity: Verbosity::Normal,
            tier: ContentTier::Bodies,
        },
        stderr_is_tty,
        mocha_theme(),
    )
}

fn inference_started() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Started {
        inference: InferenceId::mint(),
    })
}

fn reasoning_chunk(aggregated: &str) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningChunk {
        inference: InferenceId::mint(),
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    })
}

fn reasoning_settled(
    thinking: Option<&str>,
    redacted: bool,
    elapsed_millis: Option<u64>,
) -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::ReasoningSettled {
        inference: InferenceId::mint(),
        thinking: thinking.map(str::to_string),
        redacted,
        elapsed_millis,
    })
}

fn tool_started(call: ToolCall) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Started { call })
}

fn tool_completed(call: ToolCall, text: &str) -> SessionRecord {
    SessionRecord::Tool(ToolRecord::Completed {
        call,
        outcome: ToolOutcome::Success {
            text: text.to_string(),
        },
        elapsed_millis: Some(3),
    })
}

fn read_call() -> ToolCall {
    ToolCall::new(
        "read",
        agnt_runtime::tools::handler::ToolSource::Builtin,
        r#"{"path":"a.rs"}"#,
    )
}

/// The shared running glyph at the rail's first frame.
fn first_frame() -> &'static str {
    ItemStatus::InProgress.indicator_char(0)
}

/// WHILE a call reasons, THEN one rail row carries the shared running glyph in
/// front of the rail's name.
#[test]
fn a_reasoning_chunk_draws_the_live_rail_row() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, true);

    // -- Exec
    draw(&mut renderer, inference_started());
    draw(&mut renderer, reasoning_chunk("weighing the options"));

    // -- Check
    let out = strip(&sink.snapshot());
    assert!(
        out.contains(&format!("  ✻ {} Thinking", first_frame())),
        "the rail row carries the shared glyph: {out:?}"
    );
    Ok(())
}

/// WHEN the spinner policy is off, THEN no live rail row is written: the
/// cadence belongs to the spinner, and quiet mode has none.
#[test]
fn quiet_mode_draws_no_rail_row() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = StderrUiRenderer::new(
        sink.clone(),
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
            tier: ContentTier::Bodies,
        },
        true,
        mocha_theme(),
    );

    // -- Exec
    draw(&mut renderer, inference_started());
    draw(&mut renderer, reasoning_chunk("weighing the options"));
    draw(
        &mut renderer,
        reasoning_settled(Some("weighing"), false, Some(1_200)),
    );

    // -- Check
    assert_eq!(sink.snapshot(), "");
    Ok(())
}

/// WHEN the reasoning settles, THEN the row is the shared one-liner: the name
/// and the elapsed measure, painted through the shared painter.
#[test]
fn a_settled_rail_prints_the_elapsed_one_liner() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, true);

    // -- Exec
    draw(&mut renderer, inference_started());
    draw(&mut renderer, reasoning_chunk("weighing the options"));
    draw(
        &mut renderer,
        reasoning_settled(Some("weighing the options"), false, Some(1_200)),
    );

    // -- Check
    let out = sink.snapshot();
    assert!(out.contains("Thinking"), "got {out:?}");
    assert!(
        out.contains("· ⏱ 1.2s"),
        "the elapsed measure prints: {out:?}"
    );
    let expected = ReasoningEntry {
        status: ItemStatus::Done,
        thinking: Some("weighing the options".to_string()),
        redacted: false,
        elapsed_millis: Some(1_200),
    }
    .call_row()
    .styled_line(true, &mocha_theme());
    assert!(
        out.contains(&expected),
        "the shared row is painted: {out:?}"
    );
    Ok(())
}

/// WHEN a block was withheld, THEN the row is the withheld placeholder, never
/// an invented measure.
#[test]
fn a_redacted_rail_prints_the_withheld_placeholder() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, false);

    // -- Exec
    draw(&mut renderer, inference_started());
    draw(&mut renderer, reasoning_settled(None, true, None));

    // -- Check
    assert_eq!(sink.snapshot(), "  ✻ ✓ Thinking · thinking withheld\n");
    Ok(())
}

/// WHEN a call reasoned with no measure, THEN the row is the name alone: the
/// record stated no elapsed, so none is shown.
#[test]
fn a_rail_with_no_measure_shows_the_name_alone() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, false);

    // -- Exec
    draw(&mut renderer, inference_started());
    draw(
        &mut renderer,
        reasoning_settled(Some("quiet thought"), false, None),
    );

    // -- Check
    assert_eq!(sink.snapshot(), "  ✻ ✓ Thinking\n");
    Ok(())
}

/// WHEN the terminal has no color, THEN neither the rail nor the tool rows carry
/// an escape.
#[test]
fn the_live_rows_carry_no_escape_without_color() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, false);

    // -- Exec
    draw(&mut renderer, inference_started());
    draw(
        &mut renderer,
        reasoning_settled(Some("thought"), false, Some(900)),
    );
    draw(&mut renderer, tool_started(read_call()));
    draw(&mut renderer, tool_completed(read_call(), "fn a() {}"));
    renderer.flush();

    // -- Check
    let out = sink.snapshot();
    assert!(!out.contains('\x1b'), "no escapes without color: {out:?}");
    Ok(())
}

/// WHEN a tool call starts, THEN its rows carry the family decoration, the
/// shared running glyph and the tool's own name, with the arrowed payload on the
/// row under it.
#[test]
fn a_tool_start_row_carries_the_family_decoration_and_glyph() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, false);

    // -- Exec
    draw(&mut renderer, tool_started(read_call()));
    renderer.flush();

    // -- Check
    assert_eq!(
        sink.snapshot(),
        format!("  ⚙ {} read\n    → a.rs\n", first_frame())
    );
    Ok(())
}

/// WHEN a tool call completes, THEN its rows carry the same decoration with the
/// call's own disposition glyph and the measure beside the name.
#[test]
fn a_tool_completion_row_carries_the_done_glyph() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer(&sink, false);

    // -- Exec
    draw(&mut renderer, tool_completed(read_call(), "fn a() {}"));
    renderer.flush();

    // -- Check
    let out = sink.snapshot();
    assert!(
        out.starts_with(&format!(
            "  ⚙ {} read · ⏱ 3ms\n    → a.rs\n",
            ItemStatus::Done.indicator_char(0)
        )),
        "got {out:?}"
    );
    Ok(())
}
