//! Integration tests for the `main.rs` prompt and logging helpers.
//!
//! `main()` itself cannot be called from a test, but `resolve_prompt`,
//! `init_logging`, and `environment_level` are reachable and cover the CLI's
//! startup wiring.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[test]
fn test_integration_main_resolve_prompt_returns_positional() {
    // -- Exec
    let prompt = resolve_prompt(Some("hello".to_string()));

    // -- Check
    assert_eq!(prompt.as_deref(), Some("hello"));
}

#[test]
fn test_integration_main_resolve_prompt_without_positional_uses_stdin() {
    // -- Setup & Fixtures
    // The test harness inherits stdin. A terminal or an empty pipe yields no
    // prompt; a pipe that carried text yields that text.

    // -- Exec
    let prompt = resolve_prompt(None);

    // -- Check
    if let Some(text) = prompt {
        assert!(
            !text.trim().is_empty(),
            "a piped prompt must be non-empty after trimming"
        );
    }
}

#[tokio::test]
#[serial_test::serial]
async fn test_integration_main_init_logging_targets_state_dir() -> Result<()> {
    // -- Setup & Fixtures
    // No log flags: the file sink is the default, with no configuration.
    let env = support::TestEnv::new().await?;
    let cli = support::parse_cli(&["hello"])?;

    // -- Exec
    let mode = cli.instance_log_mode()?;
    cli.init_logging(mode);

    // -- Check: the instance's own file, named by the pid `LogIdentity::new`
    // read inside init_logging.
    let relative = format!(
        "{}/logs/agent-{}.log",
        agnt_runtime::utils::paths::APP_DIR_NAME,
        std::process::id()
    );
    let log_path = env.state_home_path(&relative);
    assert!(
        log_path.exists(),
        "init_logging must open the instance's log file at {}",
        log_path.display()
    );
    Ok(())
}

/// WHEN `agent a2a --mode headless` runs without `--log-level`, THEN the
/// resolved logs directory receives no instance file. The target the logger gets
/// is the drop path, and `RUST_LOG` alone does not opt the run in: an ambient
/// value in a manifest must never make a container write a file.
#[tokio::test]
#[serial_test::serial]
async fn test_integration_main_log_target_headless_without_a_level_writes_no_file() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    let cli = support::parse_cli(&["a2a", "--mode", "headless"])?;
    let _ambient = support::set_env(&[("RUST_LOG", "debug")]);
    let logs_dir = env.state_home_path(&format!(
        "{}/logs",
        agnt_runtime::utils::paths::APP_DIR_NAME
    ));

    // -- Exec
    let mode = cli.instance_log_mode()?;
    let _target = cli.log_target(mode);

    // -- Check
    assert!(
        !logs_dir.exists(),
        "headless without --log-level must open no instance file in {}",
        logs_dir.display()
    );
    Ok(())
}

/// WHEN the headless A2A worker runs with an explicit `--log-level`, THEN the
/// instance file is written exactly as on every other route: the explicit level
/// is the opt-in, `off` included (a silenced file still names the instance).
#[tokio::test]
#[serial_test::serial]
async fn test_integration_main_log_target_headless_with_a_level_writes_the_file() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    let cli = support::parse_cli(&["a2a", "--mode", "headless", "--log-level", "info"])?;

    // -- Exec
    let mode = cli.instance_log_mode()?;
    let _target = cli.log_target(mode);

    // -- Check: the role never names the file, so the pid alone names it.
    let relative = format!(
        "{}/logs/agent-{}.log",
        agnt_runtime::utils::paths::APP_DIR_NAME,
        std::process::id()
    );
    let log_path = env.state_home_path(&relative);
    assert!(
        log_path.exists(),
        "headless with --log-level must open the instance file at {}",
        log_path.display()
    );
    Ok(())
}

#[test]
fn test_integration_main_log_role_maps_every_command() -> Result<()> {
    use agnt_runtime::logging::LogRole;

    // -- Setup & Fixtures
    let cases: [(&[&str], LogRole); 8] = [
        (&[], LogRole::Tui),
        (&["acp"], LogRole::Acp),
        (&["a2a"], LogRole::A2a),
        (&["config", "init"], LogRole::Run),
        (&["models", "sync"], LogRole::Run),
        (&["provider", "auth", "status"], LogRole::Run),
        (&["mcp", "auth", "status"], LogRole::Run),
        (&["session", "list"], LogRole::Run),
    ];

    // -- Exec & Check
    for (argv, expected) in cases {
        let cli = support::parse_cli(argv)?;
        assert_eq!(cli.log_role(), expected, "agent {argv:?}");
    }
    Ok(())
}

// endregion: --- Tests
