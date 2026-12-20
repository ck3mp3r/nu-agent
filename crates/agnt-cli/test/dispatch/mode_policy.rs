use agnt_runtime::conversation::mode_logic::AgentMode;

use crate::dispatch::mode_policy::ModePolicy;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the build has no `tty` feature and the local entry point is asked to
/// serve the tty mode, THEN the run is refused by name and the refusal says how
/// to rebuild with the feature.
#[test]
fn test_mode_policy_tty_is_refused_on_the_local_entry_without_the_feature() -> Result<()> {
    // -- Setup & Fixtures
    let mode = AgentMode::Tty;

    // -- Exec
    let err = mode
        .ensure_local_entry_served()
        .err()
        .ok_or("a tty run must be refused without the tty feature")?;

    // -- Check
    let message = err.to_string();
    assert!(
        message.contains("no tty surface"),
        "the refusal names what the build lacks: {message}"
    );
    assert!(
        message.contains("cargo feature `tty`"),
        "the refusal names the feature: {message}"
    );
    assert!(
        message.contains("cargo build -p agnt-cli --features tty"),
        "the refusal names the rebuild command: {message}"
    );
    Ok(())
}

/// WHEN the build has no `tty` feature and the `agent a2a` entry point is asked
/// to serve the tty mode, THEN the run is refused by name and the refusal says
/// how to rebuild with the feature.
#[test]
fn test_mode_policy_tty_is_refused_on_the_a2a_entry_without_the_feature() -> Result<()> {
    // -- Setup & Fixtures
    let mode = AgentMode::Tty;

    // -- Exec
    let err = mode
        .ensure_a2a_entry_served()
        .err()
        .ok_or("a tty run must be refused without the tty feature")?;

    // -- Check
    let message = err.to_string();
    assert!(
        message.contains("no tty surface"),
        "the refusal names what the build lacks: {message}"
    );
    assert!(
        message.contains("cargo feature `tty`"),
        "the refusal names the feature: {message}"
    );
    assert!(
        message.contains("cargo build -p agnt-cli --features tty"),
        "the refusal names the rebuild command: {message}"
    );
    Ok(())
}
