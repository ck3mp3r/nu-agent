//! The retried call's output reset: the cursor and the buffer start clean so
//! the retry paints from its first byte.

use super::*;

#[test]
fn test_renderer_streaming_output_reset_paints_the_retry_from_clean()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures: a provisional block the retry replaces.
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
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "provisional".to_string(),
            aggregated: "provisional".to_string(),
        },
    );
    assert_eq!(
        renderer.streaming_printed_len,
        "provisional".len(),
        "the provisional chunk advanced the printed length"
    );

    // -- Exec: the typed reset, as the executor publishes it on a retry.
    narrate(&mut renderer, NarrationEvent::InferenceOutputReset);

    // -- Check: the cursor is clean, so the retry is not sliced against the
    // discarded provisional length.
    assert_eq!(
        renderer.streaming_printed_len, 0,
        "the reset must clear the printed length"
    );
    assert!(
        !renderer.streaming_started,
        "the reset must close the streaming block"
    );

    // The retry's text is shorter than the discarded provisional text; without
    // the reset it would be sliced away entirely.
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "retry".to_string(),
            aggregated: "retry".to_string(),
        },
    );
    assert_eq!(
        renderer.streaming_printed_len,
        "retry".len(),
        "the retry prints from its first byte"
    );
    draw(
        &mut renderer,
        SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 }),
    );
    renderer.flush();

    let stderr_out = String::from_utf8(stderr_bytes)?;
    assert!(
        stderr_out.contains("retry"),
        "the retry's text must reach the terminal, got {stderr_out:?}"
    );
    Ok(())
}

/// The stop record carries no retry signal: a blank-reason `Stopped` record is
/// just a stop, so the streaming cursor is left alone. The distinction is the
/// variant, never the text.
#[test]
fn test_renderer_streaming_blank_reason_stop_keeps_the_cursor()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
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
    narrate(
        &mut renderer,
        NarrationEvent::InferenceChunk {
            inference: InferenceId::mint(),
            delta: "provisional".to_string(),
            aggregated: "provisional".to_string(),
        },
    );

    // -- Exec
    draw(
        &mut renderer,
        SessionRecord::Inference(InferenceRecord::Stopped {
            cause: agnt_kernel::StopCause::Other,
            reason: "   ".to_string(),
        }),
    );

    // -- Check: the record's reason is not a retry signal.
    assert_eq!(
        renderer.streaming_printed_len,
        "provisional".len(),
        "a stop record must not reset the streaming cursor"
    );
    assert!(
        renderer.streaming_started,
        "a stop record must leave the streaming block open"
    );
    Ok(())
}
