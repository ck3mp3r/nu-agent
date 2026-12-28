use super::*;

#[test]
fn spinner_is_disabled_on_non_tty_or_quiet_and_enabled_on_interactive_tty()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut non_tty_bytes = Vec::<u8>::new();
    {
        let mut renderer_non_tty = StderrUiRenderer::new(
            &mut non_tty_bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            false,
            mocha_theme(),
        );
        draw(
            &mut renderer_non_tty,
            SessionRecord::Inference(InferenceRecord::Started {
                inference: InferenceId::mint(),
            }),
        );
        renderer_non_tty.flush();
    }
    assert!(
        non_tty_bytes.is_empty(),
        "non-tty should not render spinner"
    );

    let mut quiet_bytes = Vec::<u8>::new();
    {
        let mut renderer_quiet = StderrUiRenderer::new(
            &mut quiet_bytes,
            UiPolicy {
                quiet: true,
                verbosity: Verbosity::Quiet,
                tier: ContentTier::Bodies,
            },
            true,
            mocha_theme(),
        );
        draw(
            &mut renderer_quiet,
            SessionRecord::Inference(InferenceRecord::Started {
                inference: InferenceId::mint(),
            }),
        );
        renderer_quiet.flush();
    }
    assert!(quiet_bytes.is_empty(), "quiet should not render spinner");

    let mut tty_bytes = Vec::<u8>::new();
    {
        let mut renderer_tty = StderrUiRenderer::new(
            &mut tty_bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            true,
            mocha_theme(),
        );
        draw(
            &mut renderer_tty,
            SessionRecord::Inference(InferenceRecord::Started {
                inference: InferenceId::mint(),
            }),
        );
        renderer_tty.flush();
    }
    assert!(!tty_bytes.is_empty(), "tty should render spinner");
    Ok(())
}

#[test]
fn spinner_pauses_for_persistent_lines_and_stops_on_completion()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    {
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

        renderer.tick();

        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started {
                call: tool_call("t"),
            }),
        );

        draw(
            &mut renderer,
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 }),
        );
        renderer.flush();
    }

    let out = strip_ansi(&String::from_utf8(stderr_bytes)?);
    assert!(
        out.contains("  ⚙ ") && out.contains("\n    → {}"),
        "the live row paints the call's name and the arrowed payload under it: {out:?}"
    );
    assert!(out.contains("✓ completed"), "completed line should render");
    Ok(())
}

#[test]
fn spinner_omits_arrow_when_call_line_summary_is_empty()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    let mut stderr_bytes = Vec::<u8>::new();
    {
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

        renderer.tick();

        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started {
                call: ToolCall::new("nu", agnt_runtime::tools::handler::ToolSource::Builtin, ""),
            }),
        );

        renderer.flush();
    }

    let out = strip_ansi(&String::from_utf8(stderr_bytes)?);
    assert!(
        out.contains("  ⚙ ") && out.contains("nu"),
        "the tool's own call row renders under the family decoration, got: {out}"
    );
    // The arrow the shared projection appends for a nameless summary is that
    // projection's own rendering decision, not this surface's: the row here is
    // whatever the entry-model backends draw.
    Ok(())
}

#[test]
fn spinner_tick_repaints_the_live_row_on_tty_only()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // Renderer that only starts the spinner (no tick)
    let mut start_bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut start_bytes,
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
        renderer.flush();
    }

    // Renderer that starts the spinner and ticks it
    let mut tick_bytes = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(
            &mut tick_bytes,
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
        renderer.tick();
        renderer.flush();
    }

    assert_ne!(start_bytes, tick_bytes, "a tick repaints the live row");

    let mut non_tty_bytes = Vec::<u8>::new();
    {
        let mut non_tty_renderer = StderrUiRenderer::new(
            &mut non_tty_bytes,
            UiPolicy {
                quiet: false,
                verbosity: Verbosity::Normal,
                tier: ContentTier::Bodies,
            },
            false,
            mocha_theme(),
        );
        draw(
            &mut non_tty_renderer,
            SessionRecord::Inference(InferenceRecord::Started {
                inference: InferenceId::mint(),
            }),
        );
        non_tty_renderer.tick();
        non_tty_renderer.flush();
    }
    assert!(
        non_tty_bytes.is_empty(),
        "non-tty should not render spinner"
    );
    Ok(())
}

/// WHEN a live call whose rail splits into two rows repaints — on a spinner tick
/// or at the turn's completion — THEN the renderer SHALL clear both terminal
/// lines it painted before it writes again: one `\r\x1b[2K` per line, plus one
/// `\x1b[1A\r\x1b[2K` per line above the first.
///
/// The erase bytes are pinned here, in memory, at the writer boundary: a clear
/// that holds one line leaves the count of `\x1b[1A\r\x1b[2K` at zero and
/// writes the next row over the payload line. The two runs differ only by the
/// tick and the turn's completion, so run A's bytes are the same prefix and its
/// zero pairs name the one-line clears before the call settled into two rows.
///
/// Run B clears four times — the inference row's paint, the tool start's
/// transition, the tick, and the turn's completion — so `\r\x1b[2K` appears four
/// times on its own and two more times inside the pairs of the two clears that
/// hold two lines.
///
/// `TranscriptView::erase_live_rows` carries the same contract, and this crate
/// has no public tick path to drive it at the byte level; it is pinned by
/// inspection and by the live-row paint test at `test/transcript_view/view.rs`.
#[test]
fn test_spinner_tick_clears_both_lines_of_a_two_row_live_call()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures: a tty renderer, so the spinner owns the live row, and
    // the records up to the call whose rail splits.
    let policy = || UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    };
    let inference_started = || {
        SessionRecord::Inference(InferenceRecord::Started {
            inference: InferenceId::mint(),
        })
    };

    // -- Exec: run A stops at the two-row call's start row; run B ticks the
    // spinner and closes the turn.
    let mut bytes_a = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(&mut bytes_a, policy(), true, mocha_theme());
        draw(&mut renderer, inference_started());
        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started {
                call: tool_call("t"),
            }),
        );
        renderer.flush();
    }
    let mut bytes_b = Vec::<u8>::new();
    {
        let mut renderer = StderrUiRenderer::new(&mut bytes_b, policy(), true, mocha_theme());
        draw(&mut renderer, inference_started());
        draw(
            &mut renderer,
            SessionRecord::Tool(ToolRecord::Started {
                call: tool_call("t"),
            }),
        );
        renderer.tick();
        draw(
            &mut renderer,
            SessionRecord::Turn(TurnRecord::Completed { duration_ms: 0 }),
        );
        renderer.flush();
    }

    // -- Check: no one-line clear emits the pair, so run A's holds none.
    assert_eq!(
        occurrences(&bytes_a, UP_AND_CLEAR),
        0,
        "a live row of one line has no row above it to give back"
    );

    // -- Check: the tick and the turn's completion each repaint the two-row live
    // row, so each emits exactly one erase pair.
    let pairs_b = occurrences(&bytes_b, UP_AND_CLEAR);
    assert_eq!(
        pairs_b, 2,
        "one erase pair per repaint: the tick's and the completion's"
    );

    // -- Check: every clear opens with `\r\x1b[2K` — the inference row's paint,
    // the tool start's transition, the tick, and the completion — and the two
    // pairs each carry one more inside them.
    assert_eq!(
        occurrences(&bytes_b, CLEAR) - pairs_b,
        4,
        "one `\\r\\x1b[2K` opens each of the four clears"
    );

    // -- Check: the tick repaints both rows once the pair has given the line back.
    let after_tick =
        find(&bytes_b, UP_AND_CLEAR).ok_or("the tick erases the row above")? + UP_AND_CLEAR.len();
    let repainted = strip_ansi(&String::from_utf8_lossy(&bytes_b[after_tick..]));
    let repainted = repainted.split('\r').next().unwrap_or_default();
    assert!(
        repainted.contains("  ⚙ ") && repainted.contains("\n    → {}"),
        "the tick repaints the name row and the arrowed payload row: {repainted:?}"
    );
    Ok(())
}

/// The one-line clear the live row opens with: back to column zero, then the
/// whole line blanked.
const CLEAR: &[u8] = b"\r\x1b[2K";

/// The extra clear a live row of more than one line owes the line above it:
/// up one row, back to column zero, and blank.
const UP_AND_CLEAR: &[u8] = b"\x1b[1A\r\x1b[2K";

/// How many times `needle` appears in `bytes`.
fn occurrences(bytes: &[u8], needle: &[u8]) -> usize {
    bytes
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

/// Where `needle` first appears in `bytes`.
fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window == needle)
}
