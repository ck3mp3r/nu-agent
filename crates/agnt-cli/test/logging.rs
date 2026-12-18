//! The instance log's mode-aware file policy: which invocations write a file.
//!
//! The decision is a pure function of the parsed flags, the route, and the mode
//! the route resolved, so the tables below pin it without opening anything.
//!
//! `None` is the mode of a route that takes none — ACP and the one-shot
//! subcommands.

use super::*;

use clap::Parser;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN the A2A route resolves `headless` and carries no `--log-level`, THEN no
/// instance file is written; an explicit level — `off` included — opts back in.
#[test]
fn test_logging_writes_instance_log_is_off_only_for_headless_a2a_without_a_level() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&[&str], Option<AgentMode>, bool); 3] = [
        (&["a2a"], Some(AgentMode::Headless), false),
        (
            &["a2a", "--log-level", "info"],
            Some(AgentMode::Headless),
            true,
        ),
        (
            &["a2a", "--log-level", "off"],
            Some(AgentMode::Headless),
            true,
        ),
    ];

    // -- Exec & Check
    for (argv, mode, expected) in cases {
        let cli = parse(argv)?;
        assert_eq!(cli.writes_instance_log(mode), expected, "agent {argv:?}");
    }
    Ok(())
}

/// WHEN any other route runs, THEN the instance file is written whatever the
/// mode: the interactive modes, ACP, the standing log under the TUI, and the
/// one-shot subcommands keep the default-on behavior.
#[test]
fn test_logging_writes_instance_log_is_on_for_every_other_route() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&[&str], Option<AgentMode>); 8] = [
        (&[], Some(AgentMode::Tui)),
        (&["--mode", "tty"], Some(AgentMode::Tty)),
        (&["--mode", "headless"], Some(AgentMode::Headless)),
        (&["acp"], None),
        (&["a2a"], Some(AgentMode::Tui)),
        (&["a2a", "--mode", "tty"], Some(AgentMode::Tty)),
        (&["session", "list"], Some(AgentMode::Tui)),
        (
            &["--mode", "headless", "session", "list"],
            Some(AgentMode::Headless),
        ),
    ];

    // -- Exec & Check
    for (argv, mode) in cases {
        let cli = parse(argv)?;
        assert!(cli.writes_instance_log(mode), "agent {argv:?}");
    }
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// Parse `argv` (without the program name) into a [`Cli`].
fn parse(argv: &[&str]) -> Result<Cli> {
    let mut full = vec!["agent"];
    full.extend_from_slice(argv);
    Ok(Cli::try_parse_from(full)?)
}

// endregion: --- Test Support
