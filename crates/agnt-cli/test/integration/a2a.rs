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

/// WHEN an MCP server's handshake never answers, THEN the published URL and
/// `/ready` SHALL both answer while the connect is still in flight: the connect
/// wall delays no peer.
#[tokio::test(flavor = "multi_thread")]
#[serial_test::serial]
async fn test_integration_a2a_connect_wall_delays_neither_the_url_nor_readiness() -> Result<()> {
    // -- Setup & Fixtures
    let env = support::TestEnv::new().await?;
    env.write_config(&format!(
        "[models.default]\nmodel = \"ollama/llama3\"\n\n[providers.ollama]\nbase_url = \"{}\"\n\n[mcp.hang]\ntransport = \"stdio\"\ncommand = \"sleep\"\nargs = [\"20\"]\n",
        env.llm().uri()
    ))?;
    let (args, a2a) = support::parse_a2a_args(&[
        "a2a", "--mode", "headless", "--port", "0", "--agent", "planner", "--name", "peer",
    ])?;
    let runner = tokio::spawn(async move { dispatch::run_a2a(&args, &a2a).await });

    // -- Exec: the hung handshake is bounded by the connect's own deadline, so a
    // budget well under that deadline tells a boot that waits on it apart.
    let budget = std::time::Duration::from_secs(8);
    let base_url = wait_for_published_url(&env, budget).await?;
    let ready = wait_for_ready(&reqwest::Client::new(), &base_url, budget).await?;

    // -- Check
    assert_eq!(ready, 200, "readiness answers while the connect still runs");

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
