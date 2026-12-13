use crate::spinner::SpinnerState;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn test_spinner_new_starts_idle() -> Result<()> {
    // -- Setup & Fixtures
    let enabled = SpinnerState::new(true);
    let disabled = SpinnerState::new(false);

    // -- Exec & Check
    assert!(enabled.is_enabled(), "a spinner built enabled reports it");
    assert!(
        !enabled.is_active(),
        "a freshly built spinner has not started"
    );
    assert!(!disabled.is_enabled(), "a disabled spinner reports it");
    assert!(!disabled.is_active());
    Ok(())
}

#[test]
fn test_spinner_start_requires_enabled() -> Result<()> {
    // -- Setup & Fixtures
    let mut disabled = SpinnerState::new(false);
    let mut enabled = SpinnerState::new(true);

    // -- Exec
    disabled.start();
    enabled.start();

    // -- Check
    assert!(
        !disabled.is_active(),
        "a disabled spinner must not become active"
    );
    assert!(enabled.is_active(), "an enabled spinner starts on demand");
    Ok(())
}

#[test]
fn test_spinner_stop_deactivates() -> Result<()> {
    // -- Setup & Fixtures
    let mut spinner = SpinnerState::new(true);
    spinner.start();

    // -- Exec
    spinner.stop();

    // -- Check
    assert!(!spinner.is_active(), "stop gives the line up");
    spinner.stop();
    assert!(
        !spinner.is_active(),
        "stopping an idle spinner changes nothing"
    );
    Ok(())
}

#[test]
fn test_spinner_restarts_after_stop() -> Result<()> {
    // -- Setup & Fixtures
    let mut spinner = SpinnerState::new(true);
    spinner.start();
    spinner.stop();

    // -- Exec
    spinner.start();

    // -- Check
    assert!(
        spinner.is_active(),
        "a stopped spinner that is enabled starts again"
    );
    Ok(())
}
