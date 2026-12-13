//! The readiness probe: a route that turns ready only once the boot sequence
//! says so, beside a `/health` route that never does.

use std::collections::HashMap;
use std::sync::RwLock;

use tokio::sync::mpsc;

use crate::server::Readiness;
use crate::server::a2a_server::build_router;

use super::*;

/// WHEN a probe reaches `/ready` after the listener accepts but before the boot
/// sequence announces readiness, THEN it answers 503 and names the state.
#[tokio::test]
async fn test_server_ready_answers_503_before_the_boot_flip() -> Result<()> {
    // -- Setup & Fixtures
    let (server, _client) = test_server().await?;
    crate::test_support::install_crypto_provider();
    let probe = reqwest::Client::new();

    // -- Exec
    let resp = probe
        .get(format!("{}/ready", server.local_url))
        .send()
        .await?;

    // -- Check
    assert_eq!(resp.status(), 503);
    assert_eq!(resp.text().await?, "not ready");

    server.shutdown().await;
    Ok(())
}

/// WHEN the boot sequence flips the flag, THEN `/ready` answers 200 for every
/// subsequent probe — and the probe needs no A2A-Version header, because the
/// route is deployment ops, not A2A API surface.
#[tokio::test]
async fn test_server_ready_answers_200_after_the_boot_flip() -> Result<()> {
    // -- Setup & Fixtures
    let (server, _client) = test_server().await?;
    crate::test_support::install_crypto_provider();
    let probe = reqwest::Client::new();

    // -- Exec
    server.mark_ready();
    let resp = probe
        .get(format!("{}/ready", server.local_url))
        .send()
        .await?;

    // -- Check
    assert_eq!(resp.status(), 200);
    assert_eq!(resp.text().await?, "ready");

    server.shutdown().await;
    Ok(())
}

/// WHEN the flip runs more than once, THEN the flag stays true: the signal is
/// monotonic, so a second boot call never un-readies a serving harness.
#[tokio::test]
async fn test_server_ready_flip_is_idempotent() -> Result<()> {
    // -- Setup & Fixtures
    let (server, client) = test_server().await?;

    // -- Exec
    server.mark_ready();
    server.mark_ready();
    let resp = client
        .get(format!("{}/ready", server.local_url))
        .send()
        .await?;

    // -- Check
    assert_eq!(resp.status(), 200);
    assert_eq!(resp.text().await?, "ready");

    server.shutdown().await;
    Ok(())
}

/// WHEN a probe reaches `/health` at any point of the boot, THEN it answers
/// `ok` exactly as it does today: liveness is not readiness.
#[tokio::test]
async fn test_server_health_stays_liveness_across_the_boot_flip() -> Result<()> {
    // -- Setup & Fixtures
    let (server, client) = test_server().await?;
    let health_url = format!("{}/health", server.local_url);

    // -- Exec: bound but not booted.
    let before = client.get(&health_url).send().await?;

    // -- Check
    assert_eq!(before.status(), 200);
    assert_eq!(before.text().await?, "ok");

    // -- Exec: fully booted.
    server.mark_ready();
    let after = client.get(&health_url).send().await?;

    // -- Check
    assert_eq!(after.status(), 200);
    assert_eq!(after.text().await?, "ok");

    server.shutdown().await;
    Ok(())
}

/// WHEN the boot sequence flips the cell through one clone, THEN every clone
/// reads the flip: the handle and the state share one cell, and a second flip
/// changes nothing.
#[test]
fn test_server_readiness_cell_is_shared_across_clones() -> Result<()> {
    // -- Setup & Fixtures: the handle's cell and the state's clone of it.
    let handle_side = Readiness::default();
    let state_side = handle_side.clone();

    // -- Check: a fresh cell is not ready on either side.
    assert!(!state_side.is_ready(), "a fresh cell is not ready");

    // -- Exec
    handle_side.mark_ready();
    handle_side.mark_ready();

    // -- Check
    assert!(state_side.is_ready(), "the clone reads the handle's flip");
    Ok(())
}

/// WHEN the restart loop rebuilds its router from the shared state, THEN the
/// rebuilt router answers `/ready` 200 without a second flip: the loop re-serves
/// the same state, so the cell survives the hand-off.
#[tokio::test]
async fn test_server_ready_survives_a_router_rebuild() -> Result<()> {
    // -- Setup & Fixtures: the state a running server holds, not ready yet.
    let state = test_app_state();

    // -- Exec: router A serves; the boot flips the shared cell; the router is
    // rebuilt from a fresh clone, which is the loop's own act on a restart.
    let (before_url, before_task) = serve_router(state.clone()).await?;
    let before = probe_ready(&before_url).await?;
    state.readiness.mark_ready();
    before_task.abort();

    let (after_url, after_task) = serve_router(state.clone()).await?;
    let after = probe_ready(&after_url).await?;
    after_task.abort();

    // -- Check
    assert_eq!(before, 503, "bound but not booted: {before_url}");
    assert_eq!(
        after, 200,
        "the rebuilt router keeps the flip without a second one: {after_url}"
    );
    Ok(())
}

/// WHEN a router is built by the helper, THEN `/health` answers `ok` byte for
/// byte: the route set keeps liveness exactly where it landed.
#[tokio::test]
async fn test_server_built_router_health_is_the_plain_ok() -> Result<()> {
    // -- Setup & Fixtures
    let (base_url, task) = serve_router(test_app_state()).await?;
    crate::test_support::install_crypto_provider();

    // -- Exec
    let resp = reqwest::Client::new()
        .get(format!("{base_url}/health"))
        .send()
        .await?;

    // -- Check
    assert_eq!(resp.status(), 200);
    assert_eq!(resp.text().await?, "ok");
    task.abort();
    Ok(())
}

// region:    --- Test Support

/// The shared state a running server holds, built the way `start_with_transport`
/// builds it: the same ingredients, and a fresh not-ready cell.
fn test_app_state() -> AppState {
    let (incoming_tasks_tx, _incoming_tasks_rx) = mpsc::channel::<IncomingTask>(4);
    let (task_cancel_tx, _task_cancel_rx) = mpsc::unbounded_channel::<String>();
    AppState {
        task_store: Arc::new(InMemoryTaskStore::default()),
        agent_card: Arc::new(RwLock::new(AgentCard::default())),
        incoming_tasks_tx,
        task_cancel_tx,
        peer_cache: Arc::new(PeerCache::default()),
        files: Arc::new(RwLock::new(HashMap::new())),
        blocking_timeout: TEST_BLOCKING_TIMEOUT,
        readiness: Readiness::default(),
    }
}

/// Serve one router on an ephemeral port, answering its base URL and the task
/// that serves it.
async fn serve_router(state: AppState) -> Result<(String, tokio::task::JoinHandle<()>)> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });
    Ok((format!("http://127.0.0.1:{}", addr.port()), task))
}

/// Probe `/ready` once and answer its status code.
async fn probe_ready(base_url: &str) -> Result<u16> {
    crate::test_support::install_crypto_provider();
    let resp = reqwest::Client::new()
        .get(format!("{base_url}/ready"))
        .send()
        .await?;
    Ok(resp.status().as_u16())
}

// endregion: --- Test Support
