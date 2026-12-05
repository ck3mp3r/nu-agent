use super::*;

use super::config_support_test::{Result, parse_args};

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
        let args = parse_args(flags)?;
        let policy = resolve_ui_policy_from_clap(&args);
        assert_eq!(policy.quiet, quiet, "flags={flags:?}");
        assert_eq!(policy.verbosity, verbosity, "flags={flags:?}");
    }
    Ok(())
}
