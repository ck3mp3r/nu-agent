//! Streaming text: what the renderer prints, how the printed length grows with
//! each chunk, and how it resets between sequences.
//!
//! Every streaming fixture carries the two fields a real producer sends —
//! `delta` is the newly received text, `aggregated` is the accumulated text —
//! and the assertions read the printer's state BETWEEN chunks, so a renderer
//! that only survives a single aggregated payload fails here.

use super::*;

fn renderer_with_policy(
    sink: &SharedSink,
    quiet: bool,
    verbosity: Verbosity,
    stderr_is_tty: bool,
) -> StderrUiRenderer<SharedSink> {
    StderrUiRenderer::new(
        sink.clone(),
        UiPolicy {
            quiet,
            verbosity,
            tier: ContentTier::Bodies,
        },
        stderr_is_tty,
        mocha_theme(),
    )
}

fn turn_completed_record() -> SessionRecord {
    SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 })
}

fn inference_completed_record() -> SessionRecord {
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

#[test]
fn normal_mode_streams_text() {
    // -- Setup & Fixtures: the non-streaming producer's shape — one chunk, both
    // fields equal to the full text.
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, false, Verbosity::Normal, false);

    // -- Exec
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
            delta: "hello world".to_string(),
            aggregated: "hello world".to_string(),
        },
    );
    draw(&mut renderer, turn_completed_record());
    renderer.flush();

    // -- Check: the full text is rendered exactly once, not re-printed.
    let out = sink.snapshot();
    assert!(out.contains("hello world"), "got {out:?}");
    assert_eq!(out.matches("hello world").count(), 1, "got {out:?}");
}

#[test]
fn normal_mode_prints_each_chunk_new_suffix() -> Result<()> {
    // -- Setup & Fixtures: per-chunk delta/aggregated pairs, as chain.rs emits
    // them: `delta` is the newly received text, `aggregated` the accumulated
    // text.
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, false, Verbosity::Normal, false);
    let chunks = [
        ("hello", "hello"),
        (" ", "hello "),
        ("world", "hello world"),
    ];

    // -- Exec
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
    );

    // -- Check: nothing printed before the first chunk.
    assert_eq!(renderer.streaming_printed_len, 0, "nothing printed yet");

    // -- Exec & Check: every chunk advances the consumed length by its own
    // suffix, and the projection's one open row stays off screen until the block
    // closes.
    for (index, (delta, aggregated)) in chunks.iter().enumerate() {
        narrate(
            &mut renderer,
            NarrationEvent::InferenceChunk {
                inference: InferenceId::mint(),
                delta: delta.to_string(),
                aggregated: aggregated.to_string(),
            },
        );
        assert_eq!(
            renderer.streaming_printed_len,
            aggregated.len(),
            "consumed length after chunk {index}"
        );
        assert_eq!(sink.snapshot(), "", "nothing is final yet, chunk {index}");
    }

    // -- Exec: the turn closes.
    draw(&mut renderer, turn_completed_record());
    renderer.flush();

    // -- Check: the accumulated text is emitted once under the block's own
    // attribution, and closed by the completion newline; the turn footer follows
    // it.
    let out = sink.snapshot();
    assert!(out.starts_with("[assistant] hello world\n"), "got {out:?}");
    assert_eq!(out.matches("hello world").count(), 1, "got {out:?}");
    Ok(())
}

#[test]
fn quiet_mode_suppresses_streaming() {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, true, Verbosity::Quiet, false);

    // -- Exec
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
            delta: "hello world".to_string(),
            aggregated: "hello world".to_string(),
        },
    );
    draw(&mut renderer, turn_completed_record());
    renderer.flush();

    // -- Check
    assert!(!sink.snapshot().contains("hello world"));
    assert_eq!(
        renderer.streaming_printed_len, 0,
        "quiet mode prints nothing"
    );
}

#[test]
fn streaming_completed_resets_state() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, false, Verbosity::Normal, false);

    // -- Exec: first streaming sequence.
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
            delta: "first".to_string(),
            aggregated: "first".to_string(),
        },
    );

    // -- Check: one open row, so nothing is painted yet.
    assert_eq!(sink.snapshot(), "");
    assert_eq!(renderer.streaming_printed_len, "first".len());

    // -- Exec: close the sequence, then start a second one.
    draw(&mut renderer, turn_completed_record());

    // -- Check: the close painted the first block's row under its attribution,
    // then the turn's own row.
    assert_eq!(
        sink.snapshot(),
        "[assistant] first\n✓ completed (tools=0)\n"
    );

    // -- Exec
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
            delta: "second".to_string(),
            aggregated: "second".to_string(),
        },
    );

    // -- Check: the reset makes the second sequence consume its own bytes
    // instead of being sliced against the first sequence's length, and its own
    // block starts from a clean count.
    assert_eq!(renderer.streaming_printed_len, "second".len());
    assert_eq!(
        sink.snapshot(),
        "[assistant] first\n✓ completed (tools=0)\n",
        "the second block is not final yet"
    );

    // -- Exec
    draw(&mut renderer, turn_completed_record());
    renderer.flush();

    // -- Check: both sequences landed on their own lines.
    let out = sink.snapshot();
    assert!(out.contains("first"));
    assert!(out.contains("second"));
    assert!(
        out.lines().count() >= 2,
        "expected at least 2 lines: {out:?}"
    );
    Ok(())
}

#[test]
fn normal_mode_incremental_streaming() -> Result<()> {
    // -- Setup & Fixtures: three chunks whose deltas are the new suffixes and
    // whose aggregated values accumulate them — every intermediate state is
    // distinct.
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, false, Verbosity::Normal, false);
    let chunks = [("a", "a"), ("b", "ab"), ("c", "abc")];

    // -- Exec
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        }),
    );

    // -- Check: nothing printed before the first chunk.
    assert_eq!(renderer.streaming_printed_len, 0, "nothing printed yet");

    // -- Exec & Check: every chunk advances the consumed length to its own
    // accumulated text; the one open row is not painted until the block closes.
    for (index, (delta, aggregated)) in chunks.iter().enumerate() {
        narrate(
            &mut renderer,
            NarrationEvent::InferenceChunk {
                inference: InferenceId::mint(),
                delta: delta.to_string(),
                aggregated: aggregated.to_string(),
            },
        );
        assert_eq!(
            renderer.streaming_printed_len,
            aggregated.len(),
            "consumed length after chunk {index}"
        );
        assert_eq!(sink.snapshot(), "", "nothing is final yet, chunk {index}");
    }

    // -- Exec: the inference closes.
    draw(&mut renderer, inference_completed_record());
    renderer.flush();

    // -- Check: the accumulated text printed once — no repetition, no lost
    // suffix, no garbage.
    let out = sink.snapshot();
    assert_eq!(out, "[assistant] abc\n");
    assert_eq!(out.matches("abc").count(), 1);
    assert!(
        !out.contains("aababc"),
        "no re-print of earlier prefixes: {out:?}"
    );
    Ok(())
}

#[test]
fn spinner_stops_when_the_first_row_paints() -> Result<()> {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, false, Verbosity::Normal, true);

    // -- Exec: the spinner starts with the inference call and owns the line while
    // the projection is still open.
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
            delta: "# Title\n\n".to_string(),
            aggregated: "# Title\n\n".to_string(),
        },
    );

    // -- Check: the heading is the projection's one open row, so the spinner is
    // still the block's only feedback.
    assert!(renderer.spinner.is_active(), "the spinner keeps the line");

    // -- Exec: a second block starts, which closes the heading's row.
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "body".to_string(),
            aggregated: "# Title\n\nbody".to_string(),
        },
    );

    // -- Check: the first painted row takes the line from the spinner.
    assert!(
        !renderer.spinner.is_active(),
        "the first painted row stops the spinner"
    );
    assert!(
        sink.snapshot().contains("Title"),
        "got {:?}",
        sink.snapshot()
    );

    // -- Exec
    draw(&mut renderer, turn_completed_record());
    renderer.flush();

    // -- Check: the settled block carries the paragraph too, once.
    let out = sink.snapshot();
    assert!(out.contains("body"), "got {out:?}");
    assert_eq!(out.matches("Title").count(), 1, "got {out:?}");
    Ok(())
}

#[test]
fn streaming_adds_newline_on_completion() {
    // -- Setup & Fixtures
    let sink = SharedSink::new();
    let mut renderer = renderer_with_policy(&sink, false, Verbosity::Normal, false);

    // -- Exec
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
            delta: "no newline yet".to_string(),
            aggregated: "no newline yet".to_string(),
        },
    );
    draw(&mut renderer, turn_completed_record());
    renderer.flush();

    // -- Check: the text is un-terminated while streaming, terminated after.
    assert!(sink.snapshot().ends_with('\n'));
}
