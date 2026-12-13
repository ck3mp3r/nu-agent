//! The instance log's mode-aware file policy: which invocations write a file.
//!
//! The decision is a pure function of the parsed flags and the route, so the
//! tables below pin it without opening anything.

use super::*;

use clap::Parser;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN `agent a2a --mode headless` runs without `--log-level`, THEN no instance
/// file is written; an explicit level — `off` included — opts back in.
#[test]
fn test_logging_log_file_enabled_is_off_only_for_headless_a2a_without_a_level() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [(&[&str], bool); 3] = [
        (&["a2a", "--mode", "headless"], false),
        (&["a2a", "--mode", "headless", "--log-level", "info"], true),
        (&["a2a", "--mode", "headless", "--log-level", "off"], true),
    ];

    // -- Exec & Check
    for (argv, expected) in cases {
        let cli = parse(argv)?;
        assert_eq!(
            log_file_enabled(&cli.args, &cli.command),
            expected,
            "agent {argv:?}"
        );
    }
    Ok(())
}

/// WHEN any other route runs, THEN the instance file is written whatever the
/// mode: the interactive modes, ACP, the standing log under the TUI, and the
/// one-shot subcommands keep the default-on behavior.
#[test]
fn test_logging_log_file_enabled_is_on_for_every_other_route() -> Result<()> {
    // -- Setup & Fixtures
    let cases: [&[&str]; 7] = [
        &[],
        &["--mode", "tty"],
        &["--mode", "headless"],
        &["acp"],
        &["a2a"],
        &["a2a", "--mode", "tty"],
        &["--mode", "headless", "session", "list"],
    ];

    // -- Exec & Check
    for argv in cases {
        let cli = parse(argv)?;
        assert!(log_file_enabled(&cli.args, &cli.command), "agent {argv:?}");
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
