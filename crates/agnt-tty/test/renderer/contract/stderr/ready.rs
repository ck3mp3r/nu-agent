use super::*;

/// WHEN the boot-complete row is drawn, THEN the surface carries exactly one row
/// naming the agent, the bound URL and the ready marker.
#[test]
fn stderr_renderer_draws_one_ready_row_naming_agent_url_and_state()
-> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let mut bytes = Vec::<u8>::new();
    let mut renderer = StderrUiRenderer::new(&mut bytes, every_row_policy(), false, mocha_theme());

    // -- Exec
    renderer.draw_ready("planner", "http://127.0.0.1:7788");

    // -- Check
    let out = String::from_utf8(bytes)?;
    assert_eq!(out.lines().count(), 1, "one row, got: {out:?}");
    assert!(out.contains("agent=planner"), "got: {out:?}");
    assert!(out.contains("http://127.0.0.1:7788"), "got: {out:?}");
    assert!(out.contains("ready"), "got: {out:?}");
    Ok(())
}

/// WHEN the operator passed `-q`, THEN the boot-complete row is suppressed: the
/// one recorded override gates it, as it gates every other row.
#[test]
fn ready_row_is_suppressed_by_quiet() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let mut bytes = Vec::<u8>::new();
    let policy = UiPolicy {
        quiet: true,
        verbosity: Verbosity::Quiet,
        tier: ContentTier::Bodies,
    };
    let mut renderer = StderrUiRenderer::new(&mut bytes, policy, false, mocha_theme());

    // -- Exec
    renderer.draw_ready("planner", "http://127.0.0.1:7788");

    // -- Check
    assert!(
        String::from_utf8(bytes)?.trim().is_empty(),
        "quiet suppresses the boot row"
    );
    Ok(())
}

/// WHEN any verbosity runs without `-q`, THEN the boot row prints: it is
/// always-on content, not a bucket behind a verbosity gate.
#[test]
fn ready_row_is_drawn_at_every_verbosity() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    for verbosity in [
        Verbosity::Normal,
        Verbosity::Verbose,
        Verbosity::VeryVerbose,
        Verbosity::Trace,
    ] {
        let mut bytes = Vec::<u8>::new();
        let policy = UiPolicy {
            quiet: false,
            verbosity,
            tier: ContentTier::Calls,
        };
        let mut renderer = StderrUiRenderer::new(&mut bytes, policy, false, mocha_theme());

        // -- Exec
        renderer.draw_ready("planner", "http://127.0.0.1:7788");

        // -- Check
        let out = String::from_utf8(bytes)?;
        assert_eq!(out.lines().count(), 1, "{verbosity:?} draws it: {out:?}");
    }
    Ok(())
}

/// WHEN the surface paints in color, THEN the boot row is styled through the
/// theme like every other row; with color off the row is plain.
#[test]
fn ready_row_is_styled_through_the_theme() -> core::result::Result<(), Box<dyn std::error::Error>> {
    // -- Setup & Fixtures
    let mut colored = Vec::<u8>::new();
    let mut plain = Vec::<u8>::new();
    let mut colored_renderer =
        StderrUiRenderer::new(&mut colored, every_row_policy(), true, mocha_theme());
    let mut plain_renderer =
        StderrUiRenderer::new(&mut plain, every_row_policy(), false, mocha_theme());

    // -- Exec
    colored_renderer.draw_ready("planner", "http://127.0.0.1:7788");
    plain_renderer.draw_ready("planner", "http://127.0.0.1:7788");

    // -- Check
    let colored = String::from_utf8(colored)?;
    let plain = String::from_utf8(plain)?;
    assert!(colored.contains('\u{1b}'), "styled: {colored:?}");
    assert!(!plain.contains('\u{1b}'), "plain: {plain:?}");
    assert!(colored.contains(plain.trim_end()), "same row, painted");
    Ok(())
}

// region:    --- Test Support

/// The policy every non-quiet case here runs: nothing suppressed.
fn every_row_policy() -> UiPolicy {
    UiPolicy {
        quiet: false,
        verbosity: Verbosity::Normal,
        tier: ContentTier::Bodies,
    }
}

// endregion: --- Test Support
