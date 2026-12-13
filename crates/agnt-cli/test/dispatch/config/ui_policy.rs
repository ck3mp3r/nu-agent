use super::*;

use super::config_support_test::{Result, parse_args};

use agnt_runtime::conversation::mode_logic::AgentMode;
use agnt_tty::policy::Verbosity;

#[test]
fn test_dispatch_config_ui_policy_from_flags() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&[&str], bool, Verbosity)> = vec![
        (&[], false, Verbosity::Normal),
        (&["-q"], true, Verbosity::Quiet),
        (&["-v"], false, Verbosity::Verbose),
        (&["-vv"], false, Verbosity::VeryVerbose),
        (&["-vvv"], false, Verbosity::Trace),
        (&["-vvvv"], false, Verbosity::Trace),
        (&["-q", "-vvv"], true, Verbosity::Quiet),
    ];

    // -- Exec & Check
    for (flags, quiet, verbosity) in cases {
        for mode in [AgentMode::Tui, AgentMode::Tty, AgentMode::Headless] {
            let args = parse_args(flags)?;
            let policy = resolve_ui_policy_from_clap(&args, mode);
            assert_eq!(policy.quiet, quiet, "flags={flags:?} mode={mode:?}");
            assert_eq!(policy.verbosity, verbosity, "flags={flags:?} mode={mode:?}");
        }
    }
    Ok(())
}

/// WHEN the mode resolves its tool-body gate, THEN the interactive surfaces
/// keep their bodies at every verbosity while the headless log gains them only
/// once the operator raises `-v`.
#[test]
fn test_dispatch_config_ui_policy_tool_bodies_follow_the_mode() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&[&str], AgentMode, ContentTier)> = vec![
        (&[], AgentMode::Tui, ContentTier::Bodies),
        (&[], AgentMode::Tty, ContentTier::Bodies),
        (&["-q"], AgentMode::Tty, ContentTier::Bodies),
        (&["-v"], AgentMode::Tty, ContentTier::Bodies),
        (&[], AgentMode::Headless, ContentTier::Signals),
        (&["-q"], AgentMode::Headless, ContentTier::Signals),
        (&["-v"], AgentMode::Headless, ContentTier::Calls),
        (&["-vv"], AgentMode::Headless, ContentTier::Bodies),
    ];

    // -- Exec & Check
    for (flags, mode, expected) in cases {
        let args = parse_args(flags)?;
        let policy = resolve_ui_policy_from_clap(&args, mode);
        assert_eq!(policy.tier, expected, "flags={flags:?} mode={mode:?}");
    }
    Ok(())
}
