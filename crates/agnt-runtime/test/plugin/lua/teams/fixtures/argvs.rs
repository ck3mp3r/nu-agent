//! The argv log both multiplexer stubs write: the argv of every call they took,
//! one call per line, each word between angle brackets.

use std::path::Path;

use super::super::super::support::Result;

// region:    --- Argvs

/// The argv of every call the stub at `log` recorded, in the order they arrived.
pub(crate) fn calls_in(log: &Path) -> Result<Vec<Vec<String>>> {
    if !log.exists() {
        return Ok(Vec::new());
    }
    Ok(std::fs::read_to_string(log)?
        .lines()
        .map(|line| {
            line.split(['<', '>'])
                .filter(|word| !word.is_empty())
                .map(str::to_string)
                .collect()
        })
        .collect())
}

/// Assert the stub at `log` recorded exactly `expected`: one argv per call, in
/// call order.
pub(crate) fn assert_argvs(log: &Path, expected: &[&[&str]]) -> Result<()> {
    let recorded = calls_in(log)?;
    let expected: Vec<Vec<String>> = expected
        .iter()
        .map(|argv| argv.iter().map(|word| (*word).to_string()).collect())
        .collect();
    assert_eq!(
        recorded, expected,
        "the stub must record every call's argv, in call order"
    );
    Ok(())
}

// endregion: --- Argvs
