use super::*;

use super::config_support_test::{Result, parse_args};

/// WHEN the flag is absent, THEN the surface's format is the mode's own: the
/// headless standing log writes JSON, every other mode the painted rows.
#[test]
fn test_dispatch_config_log_surface_defaults_by_mode() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;
    let cases = [
        (AgentMode::Headless, LogFormat::Json),
        (AgentMode::Tui, LogFormat::Text),
        (AgentMode::Tty, LogFormat::Text),
    ];

    // -- Exec & Check
    for (mode, expected) in cases {
        assert_eq!(
            resolve_log_surface_from_clap(&args, mode, false).format(),
            expected,
            "mode: {mode:?}"
        );
    }
    Ok(())
}

/// WHEN `--log-format` is passed, THEN it wins over the mode's default in both
/// directions.
#[test]
fn test_dispatch_config_log_surface_flag_wins_over_the_mode() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        ("json", AgentMode::Tty, LogFormat::Json),
        ("text", AgentMode::Headless, LogFormat::Text),
        ("json", AgentMode::Headless, LogFormat::Json),
        ("text", AgentMode::Tui, LogFormat::Text),
    ];

    // -- Exec & Check
    for (flag, mode, expected) in cases {
        let args = parse_args(&["--log-format", flag])?;
        assert_eq!(
            resolve_log_surface_from_clap(&args, mode, true).format(),
            expected,
            "flag: {flag}, mode: {mode:?}"
        );
    }
    Ok(())
}

/// WHEN stderr is not a terminal, THEN the surface says so: the terminal fact is
/// the caller's, carried through unchanged.
#[test]
fn test_dispatch_config_log_surface_carries_the_terminal_fact() -> Result<()> {
    // -- Setup & Fixtures
    let args = parse_args(&[])?;

    // -- Exec & Check
    assert!(
        resolve_log_surface_from_clap(&args, AgentMode::Tui, true).is_tty(),
        "a terminal takes the colour and the spinner"
    );
    assert!(
        !resolve_log_surface_from_clap(&args, AgentMode::Headless, false).is_tty(),
        "a container paints no escape"
    );
    Ok(())
}

/// WHEN `--log-format` names no known format, THEN the parse refuses it: a
/// misspelt format is a flag error, never a silent fallback.
#[test]
fn test_dispatch_config_log_surface_rejects_an_unknown_format() -> Result<()> {
    // -- Setup & Fixtures
    let refused = ["yaml", "JSON", "jsonl", ""];

    // -- Exec & Check
    for flag in refused {
        let parsed = parse_args(&["--log-format", flag]);
        assert!(
            parsed.is_err(),
            "`{flag}` names no format, so the flag must be refused"
        );
    }
    Ok(())
}
