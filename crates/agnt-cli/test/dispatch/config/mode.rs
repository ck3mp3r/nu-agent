//! The execution mode's precedence: `--mode` > `AGENT_MODE` > config.toml
//! `mode` > the built-in `tui`.

use super::*;

use agnt_runtime::utils::env_map::EnvMap;

use super::config_support_test::{Result, parse_args, write_config};

/// An environment map carrying `AGENT_MODE`.
fn env_with_mode(mode: &str) -> EnvMap {
    EnvMap::from([("AGENT_MODE".to_string(), mode.to_string())])
}

// region:    --- Tests

/// WHEN `--mode tty` runs over `AGENT_MODE=headless` and `mode = "headless"`,
/// THEN the flag wins.
#[test]
fn test_dispatch_config_resolve_mode_flag_wins_over_env_and_config() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(&dir, "mode = \"headless\"")?;
    let args = parse_args(&["--mode", "tty"])?;

    // -- Exec
    let mode = args.resolve_mode(&env_with_mode("headless"), &config_path)?;

    // -- Check
    assert_eq!(mode, AgentMode::Tty);
    Ok(())
}

/// WHEN `AGENT_MODE=tty` runs over `mode = "headless"`, THEN the environment
/// wins.
#[test]
fn test_dispatch_config_resolve_mode_env_wins_over_config() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(&dir, "mode = \"headless\"")?;
    let args = parse_args(&[])?;

    // -- Exec
    let mode = args.resolve_mode(&env_with_mode("tty"), &config_path)?;

    // -- Check
    assert_eq!(mode, AgentMode::Tty);
    Ok(())
}

/// WHEN only config.toml names a mode, THEN the key wins over the built-in.
#[test]
fn test_dispatch_config_resolve_mode_config_wins_over_built_in() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(&dir, "mode = \"tty\"")?;
    let args = parse_args(&[])?;

    // -- Exec
    let mode = args.resolve_mode(&EnvMap::new(), &config_path)?;

    // -- Check
    assert_eq!(mode, AgentMode::Tty);
    Ok(())
}

/// WHEN none of the three names a mode, THEN the run lands in the TUI.
#[test]
fn test_dispatch_config_resolve_mode_defaults_to_tui() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(&dir, "theme = \"catppuccin-latte\"")?;
    let args = parse_args(&[])?;

    // -- Exec
    let mode = args.resolve_mode(&EnvMap::new(), &config_path)?;

    // -- Check
    assert_eq!(mode, AgentMode::Tui);
    Ok(())
}

/// WHEN no config.toml exists at all, THEN the run still lands in the TUI: an
/// absent file is an unset key, not an error.
#[test]
fn test_dispatch_config_resolve_mode_defaults_to_tui_without_a_config_file() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = dir.path().join("absent.toml");
    let args = parse_args(&[])?;

    // -- Exec
    let mode = args.resolve_mode(&EnvMap::new(), &config_path)?;

    // -- Check
    assert_eq!(mode, AgentMode::Tui);
    Ok(())
}

/// WHEN `AGENT_MODE` holds a value no mode answers to, THEN the run errors
/// naming the variable and the legal values.
#[test]
fn test_dispatch_config_resolve_mode_rejects_unknown_env_value() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(&dir, "mode = \"tty\"")?;
    let args = parse_args(&[])?;

    // -- Exec
    let err = args
        .resolve_mode(&env_with_mode("bogus"), &config_path)
        .err()
        .ok_or("an unknown AGENT_MODE value must be refused")?;

    // -- Check
    let message = err.to_string();
    assert!(
        message.contains("AGENT_MODE") && message.contains("tui, tty, headless"),
        "the error must name the variable and the legal values: {message}"
    );
    Ok(())
}

/// WHEN the config carries a value no mode answers to, THEN the run errors
/// naming the key and the legal values.
#[test]
fn test_dispatch_config_resolve_mode_rejects_unknown_config_value() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let config_path = write_config(&dir, "mode = \"bogus\"")?;
    let args = parse_args(&[])?;

    // -- Exec
    let err = args
        .resolve_mode(&EnvMap::new(), &config_path)
        .err()
        .ok_or("an unknown config mode value must be refused")?;

    // -- Check
    let message = err.to_string();
    assert!(
        message.contains("mode") && message.contains("tui, tty, headless"),
        "the error must name the key and the legal values: {message}"
    );
    Ok(())
}

// endregion: --- Tests
