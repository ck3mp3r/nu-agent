//! The conversation rows: the prompt a turn was started with, and the answer it
//! streamed.
//!
//! Both are the log's content — what a reader came for — so both are always-on
//! at every verbosity and answered only by the operator's `-q`. The prompt comes
//! from the record's own field; the answer's attribution comes from the surface
//! knowing that this block is the turn's answer, never from parsing its text.
//! The thinking rail stays a one-liner: reasoning text is not conversation.

use super::*;

use agnt_kernel::bus::LifecycleEvent;

use crate::renderer::RenderInput;

// region:    --- Tests

/// WHEN the lane delivers `TurnStarted`, THEN the log opens with the prompt the
/// record carries as a user row, and the boundary's attribution follows it.
#[test]
fn turn_started_prints_the_prompt_as_a_user_row() -> TestResult<()> {
    // -- Exec
    let out = draw_lifecycle(
        loud(Verbosity::Normal, false),
        &[LifecycleEvent::TurnStarted {
            prompt: "summarise the release notes".to_string(),
            task_id: Some("t-7".to_string()),
        }],
    )?;

    // -- Check: the prompt row comes first, the attribution row under it.
    let rows: Vec<&str> = out.lines().collect();
    let prompt = rows.first().ok_or("the prompt row")?;
    assert_eq!(
        *prompt, "╎ summarise the release notes",
        "the prompt is the turn's first row: {rows:?}"
    );
    let boundary = rows.get(1).ok_or("the boundary row")?;
    assert!(
        boundary.contains("turn started") && boundary.contains("t-7"),
        "the boundary follows the prompt and names the task: {rows:?}"
    );
    Ok(())
}

/// WHEN a turn belongs to no peer task, THEN its prompt still prints: the
/// conversation is the content, the attribution is the extra.
#[test]
fn a_turn_without_a_task_still_prints_its_prompt() -> TestResult<()> {
    // -- Exec
    let out = draw_lifecycle(
        loud(Verbosity::Normal, false),
        &[LifecycleEvent::TurnStarted {
            prompt: "what changed today?".to_string(),
            task_id: None,
        }],
    )?;

    // -- Check
    assert!(
        out.starts_with("╎ what changed today?"),
        "the prompt prints without an attribution: {out:?}"
    );
    assert!(
        !out.contains("task="),
        "no task is named when the record names none: {out:?}"
    );
    Ok(())
}

/// WHEN the log runs at every verbosity, THEN the prompt row prints anyway: it
/// is content, not a body behind `-v`. `-q` silences it with everything else.
#[test]
fn the_prompt_row_streams_at_every_verbosity() -> TestResult<()> {
    // -- Setup & Fixtures
    let events = [LifecycleEvent::TurnStarted {
        prompt: "summarise the release notes".to_string(),
        task_id: Some("t-3".to_string()),
    }];

    // -- Exec & Check
    for verbosity in [
        Verbosity::Normal,
        Verbosity::Verbose,
        Verbosity::VeryVerbose,
        Verbosity::Trace,
    ] {
        let out = draw_lifecycle(loud(verbosity, false), &events)?;
        assert!(
            out.starts_with("╎ summarise the release notes"),
            "the prompt prints at {verbosity:?}: {out:?}"
        );
    }
    let quiet = draw_lifecycle(
        UiPolicy {
            quiet: true,
            verbosity: Verbosity::Quiet,
            tier: ContentTier::Bodies,
        },
        &events,
    )?;
    assert!(quiet.is_empty(), "quiet silences the prompt: {quiet:?}");
    Ok(())
}

/// WHEN the turn streams an answer, THEN its block opens attributed as the
/// assistant's, once, before its own rows.
#[test]
fn the_answer_block_opens_attributed_as_the_assistant() -> TestResult<()> {
    // -- Setup & Fixtures: a heading and a paragraph, so the heading's row closes
    // while the block still streams.
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            loud(Verbosity::Normal, false),
            false,
            mocha_theme(),
        );

        // -- Exec
        narrate(&mut renderer, inference_chunk("# Title\n\nbody"));
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(
        out.starts_with("  Title"),
        "the block opens with its attribution: {out:?}"
    );
    assert_eq!(
        out.matches("Title").count(),
        1,
        "the block opens once, not per row: {out:?}"
    );
    Ok(())
}

/// WHEN a call answers in one row, THEN that row is on screen once the call
/// settles: an answer never vanishes at the boundary, and an open row is never
/// painted while a later chunk can still extend it.
#[test]
fn a_single_row_answer_lands_on_settle() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            loud(Verbosity::Normal, false),
            false,
            mocha_theme(),
        );

        // -- Exec: one chunk whose only row is the projection's open row, then the
        // call settling.
        narrate(&mut renderer, inference_chunk("Hello."));
        draw(&mut renderer, inference_completed());
        renderer.flush();
    }

    // -- Check: the row printed exactly once, attributed.
    assert_eq!(String::from_utf8(bytes)?, "  Hello.\n");
    Ok(())
}

/// WHEN every thinking record arrives, THEN no reasoning text prints: the rail
/// stays a one-liner and the drawn conversation is the answer alone.
#[test]
fn thinking_stays_hidden() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut bytes = Vec::<u8>::new();
    let thought = "weighing the options at length";
    {
        let mut renderer = StderrUiRenderer::new(
            &mut bytes,
            loud(Verbosity::Normal, false),
            false,
            mocha_theme(),
        );

        // -- Exec
        draw(
            &mut renderer,
            SessionRecord::Inference(InferenceRecord::ReasoningChunk {
                inference: InferenceId::mint(),
                delta: thought.to_string(),
                aggregated: thought.to_string(),
            }),
        );
        draw(
            &mut renderer,
            SessionRecord::Inference(InferenceRecord::ReasoningSettled {
                inference: InferenceId::mint(),
                thinking: Some(thought.to_string()),
                redacted: false,
                elapsed_millis: Some(1_200),
            }),
        );
        renderer.flush();
    }

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert!(!out.contains(thought), "no reasoning text: {out:?}");
    assert!(out.contains("Thinking"), "the rail is a one-liner: {out:?}");
    Ok(())
}

/// WHEN the prompt row paints with colors on, THEN its rail and its prose SHALL ride
/// the user surface: the gutter is a cell of the row, never text prepended beside it.
#[test]
fn the_prompt_row_paints_the_user_surface_under_rail_and_prose() -> TestResult<()> {
    // -- Setup & Fixtures
    let theme = mocha_theme();
    let band = format!(
        "48;2;{};{};{}",
        theme.user_surface.r, theme.user_surface.g, theme.user_surface.b
    );
    let mut bytes = Vec::<u8>::new();

    // -- Exec
    {
        let mut renderer =
            StderrUiRenderer::new(&mut bytes, loud(Verbosity::Normal, false), true, theme);
        renderer.draw(RenderInput::Lifecycle(&LifecycleEvent::TurnStarted {
            prompt: "what changed today?".to_string(),
            task_id: None,
        }));
        renderer.flush();
    }

    // -- Check: the rail opens the row inside the surface's paint, so no cell of the
    // block falls back to the terminal's own background.
    let out = String::from_utf8(bytes)?;
    let prompt = out.lines().next().ok_or("the prompt row")?;
    assert!(
        strip_ansi(prompt).starts_with("╎ what changed today?"),
        "the rail opens the row: {prompt:?}"
    );
    let head_escape = prompt.split('m').next().unwrap_or_default();
    assert!(
        head_escape.contains(&band),
        "the head is a cell of the row: {prompt:?}"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

type TestResult<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// A run with no suppression and the bodies gate set by the caller.
fn loud(verbosity: Verbosity, bodies: bool) -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity,
        tier: tier_of(bodies),
    }
}

/// Draw `events` as lifecycle data through a plain renderer and answer its
/// output.
fn draw_lifecycle(ui_policy: UiPolicy, events: &[LifecycleEvent]) -> TestResult<String> {
    let mut bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(&mut bytes, ui_policy, false, mocha_theme());
        for event in events {
            renderer.draw(RenderInput::Lifecycle(event));
        }
        renderer.flush();
    }
    Ok(String::from_utf8(bytes)?)
}

/// One streamed chunk carrying the whole text so far.
fn inference_chunk(aggregated: &str) -> NarrationEvent {
    NarrationEvent::InferenceChunk {
        inference: InferenceId::mint(),
        delta: aggregated.to_string(),
        aggregated: aggregated.to_string(),
    }
}

/// The call settling with no usage to report.
fn inference_completed() -> SessionRecord {
    SessionRecord::Inference(InferenceRecord::Completed {
        usage: Usage {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: None,
            reasoning_tokens: None,
            cost: None,
            cost_complete: true,
        },
    })
}

// endregion: --- Test Support
