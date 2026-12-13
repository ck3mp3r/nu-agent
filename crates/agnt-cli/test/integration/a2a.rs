//! Integration tests for `dispatch::run_a2a`.
//!
//! The mode is what `--mode` names, never the terminal state: the standing log is
//! reached with `--mode headless` in every environment, and TTY mode is refused
//! until the interactive prompt loop lands.

use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[tokio::test(flavor = "multi_thread")]
/// WHEN `agent a2a --mode headless` runs, THEN the standing log SHALL start and
/// keep serving instead of failing for a missing prompt.
#[serial_test::serial]
async fn test_integration_a2a_run_a2a_starts_the_standing_log() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    env.write_default_config()?;
    let (args, a2a) = support::parse_a2a_args(&[
        "a2a", "--mode", "headless", "--port", "0", "--agent", "planner", "--name", "peer",
    ])?;

    // -- Exec: a standing mode does not return while its server is up, so the
    // budget is what the check reads.
    let outcome = tokio::time::timeout(
        std::time::Duration::from_millis(400),
        dispatch::run_a2a(&args, &a2a),
    )
    .await;

    // -- Check
    assert!(
        outcome.is_err(),
        "the A2A log stands while the server runs, got {outcome:?}"
    );
    Ok(())
}

/// WHEN the A2A subcommand resolves a persona, THEN the standing log SHALL come
/// up with it rather than failing for a missing prompt.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_integration_a2a_run_a2a_stands_with_a_persona() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    env.write_default_config()?;
    let (args, a2a) = support::parse_a2a_args(&[
        "a2a",
        "--mode",
        "headless",
        "--port",
        "0",
        "--mesh-key",
        "agnt-cli-integration",
        "--agent",
        "planner",
        "--name",
        "peer",
    ])?;

    // -- Exec
    let outcome = tokio::time::timeout(
        std::time::Duration::from_millis(400),
        dispatch::run_a2a(&args, &a2a),
    )
    .await;

    // -- Check
    assert!(
        outcome.is_err(),
        "the A2A log stands with its persona resolved, got {outcome:?}"
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_integration_a2a_run_a2a_missing_config_errors() -> Result<()> {
    // -- Setup & Fixtures
    let _env = support::TestEnv::new().await?;
    let (args, a2a) = support::parse_a2a_args(&["a2a", "--port", "0"])?;

    // -- Exec
    let err = dispatch::run_a2a(&args, &a2a)
        .await
        .err()
        .ok_or("a missing config.toml must fail")?;

    // -- Check
    assert!(
        err.to_string().contains("No configuration found"),
        "got: {err}"
    );
    Ok(())
}

/// WHEN `agent a2a` is asked for TTY mode, THEN the run SHALL refuse it by name
/// instead of drawing a TUI or degrading to another mode: the interactive prompt
/// loop over the A2A context has not landed.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_integration_a2a_run_a2a_refuses_tty_mode() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    env.write_default_config()?;
    let (args, a2a) = support::parse_a2a_args(&[
        "a2a", "--mode", "tty", "--port", "0", "--agent", "planner", "--name", "peer",
    ])?;

    // -- Exec
    let err = dispatch::run_a2a(&args, &a2a)
        .await
        .err()
        .ok_or("a2a --mode tty must be refused")?;

    // -- Check
    assert!(
        err.to_string().contains("not wired yet"),
        "the refusal must name the mode: {err}"
    );
    Ok(())
}

/// WHEN `agent a2a --mode tty` is refused, THEN the refusal SHALL come before
/// the server binds: no startup runs for a mode no run can use, so a missing
/// configuration never masks the refusal.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_integration_a2a_run_a2a_refuses_tty_before_startup() -> Result<()> {
    // -- Setup & Fixtures: no config.toml, so a startup that began would report it.
    let _env = support::TestEnv::new().await?;
    let (args, a2a) = support::parse_a2a_args(&["a2a", "--mode", "tty", "--port", "0"])?;

    // -- Exec
    let err = dispatch::run_a2a(&args, &a2a)
        .await
        .err()
        .ok_or("a2a --mode tty must be refused")?;

    // -- Check
    assert!(
        err.to_string().contains("not wired yet"),
        "the refusal must precede the runtime build: {err}"
    );
    Ok(())
}

/// WHEN the headless harness has finished booting, THEN `/ready` SHALL answer
/// 200 while `/health` answered `ok` from the moment the listener bound:
/// readiness names the boot seam, liveness names the listener.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_integration_a2a_ready_answers_200_once_the_harness_is_booted() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    env.write_default_config()?;
    let (args, a2a) = support::parse_a2a_args(&[
        "a2a", "--mode", "headless", "--port", "0", "--agent", "planner", "--name", "peer",
    ])?;
    let runner = tokio::spawn(async move { dispatch::run_a2a(&args, &a2a).await });

    // -- Exec: the daemon publishes its bound URL the moment it binds, so the
    // probe reaches the server before the harness can have finished booting.
    let boot_budget = std::time::Duration::from_secs(30);
    let base_url = wait_for_published_url(&env, boot_budget).await?;
    let probe = reqwest::Client::new();
    let health = probe.get(format!("{base_url}/health")).send().await?;
    let ready = wait_for_ready(&probe, &base_url, boot_budget).await?;

    // -- Check
    assert_eq!(health.status(), 200, "liveness answers from the bind");
    assert_eq!(health.text().await?, "ok");
    assert_eq!(ready, 200, "readiness answers once booted");

    runner.abort();
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// Poll the URL file the daemon publishes until it appears, or `budget` expires.
async fn wait_for_published_url(
    env: &support::TestEnv,
    budget: std::time::Duration,
) -> Result<String> {
    let dir = env.cache_home_path("nu-agent/teams/agents");
    let deadline = tokio::time::Instant::now() + budget;
    loop {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if entry.path().extension().and_then(|ext| ext.to_str()) != Some("url") {
                    continue;
                }
                let url = std::fs::read_to_string(entry.path())?.trim().to_string();
                if !url.is_empty() {
                    return Ok(url);
                }
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "no A2A URL published under {} within {budget:?}",
                dir.display()
            )
            .into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// Poll `/ready` until it answers 200, or `budget` expires.
async fn wait_for_ready(
    probe: &reqwest::Client,
    base_url: &str,
    budget: std::time::Duration,
) -> Result<u16> {
    let deadline = tokio::time::Instant::now() + budget;
    loop {
        if let Ok(resp) = probe.get(format!("{base_url}/ready")).send().await {
            let status = resp.status().as_u16();
            if status == 200 {
                return Ok(status);
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!("/ready never answered 200 within {budget:?}").into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

// endregion: --- Test Support
