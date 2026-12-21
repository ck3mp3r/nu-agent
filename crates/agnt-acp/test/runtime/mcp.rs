//! MCP merge and background-connect tests for `build_acp_runtime()`.

use super::runtime_support::*;
use super::*;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// ---------------------------------------------------------------------------
// MCP merge
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_runtime_build_acp_runtime_merges_distinct_mcp_servers() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let temp = tempfile::tempdir()?;
    let config = format!(
        "{BASE_CONFIG}\n[mcp.config_only]\ntransport = \"http\"\nurl = \"http://127.0.0.1:9/mcp\"\nenabled = false\n"
    );
    let config_path = write_config(temp.path(), &config)?;
    let store = memory_store_type();
    let client_servers = vec![disabled_http_server("client_only")];

    // -- Exec
    let runtime = build_runtime(make_params(
        temp.path().to_path_buf(),
        config_path,
        client_servers,
        store,
    ))
    .await
    .map_err(|e| format!("should build runtime: {e:?}"))?;
    let names = lifecycle_names(&runtime);

    // -- Check
    assert_eq!(
        names,
        vec!["client_only".to_string(), "config_only".to_string()],
        "servers unique to either source must all be present"
    );
    Ok(())
}

#[tokio::test]
async fn test_runtime_build_acp_runtime_client_mcp_server_wins_on_collision() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    // The config.toml server is enabled; the client server of the same name is
    // disabled. Only a client-wins merge leaves the merged entry disabled — and
    // therefore leaves the runtime constructible without a reachable endpoint.
    let temp = tempfile::tempdir()?;
    let config = format!(
        "{BASE_CONFIG}\n[mcp.shared]\ntransport = \"http\"\nurl = \"http://127.0.0.1:9/mcp\"\nenabled = true\n"
    );
    let config_path = write_config(temp.path(), &config)?;
    let store = memory_store_type();
    let client_servers = vec![disabled_http_server("shared")];

    // -- Exec
    let runtime = build_runtime(make_params(
        temp.path().to_path_buf(),
        config_path,
        client_servers,
        store,
    ))
    .await
    .map_err(|e| format!("should build runtime: {e:?}"))?;
    let projection = runtime.mcp_lifecycle_projection();

    // -- Check
    assert_eq!(
        projection.len(),
        1,
        "a name collision must collapse to one merged server, got: {projection:?}"
    );
    let shared = projection
        .first()
        .ok_or("merged projection must hold the shared server")?;
    assert_eq!(shared.name, "shared");
    assert!(
        !shared.enabled,
        "the client server must replace the config.toml server of the same name"
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Background connect
// ---------------------------------------------------------------------------

/// IF the merged server list is empty, THEN the builder SHALL spawn no connect.
#[tokio::test]
async fn test_runtime_build_acp_runtime_no_mcp_server_spawns_no_connect() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let temp = tempfile::tempdir()?;
    let config_path = write_config(temp.path(), BASE_CONFIG)?;
    let store = memory_store_type();

    // -- Exec
    let (runtime, mcp_connect) = build_acp_runtime(make_params(
        temp.path().to_path_buf(),
        config_path,
        Vec::new(),
        store,
    ))
    .await
    .map_err(|e| format!("should build runtime: {e:?}"))?;

    // -- Check
    assert!(
        mcp_connect.is_none(),
        "a session with no MCP server must spawn no connect"
    );
    assert!(
        runtime.mcp_lifecycle_projection().is_empty(),
        "no configured server means no connecting row"
    );
    Ok(())
}

/// IF the merged server list names a server, THEN the builder SHALL hand back
/// the connect's receiving end for the session to settle at its first prompt.
#[tokio::test]
async fn test_runtime_build_acp_runtime_configured_server_spawns_a_connect() -> Result<()> {
    // -- Setup & Fixtures
    force_env_only_vault();
    let temp = tempfile::tempdir()?;
    let config_path = write_config(temp.path(), BASE_CONFIG)?;
    let store = memory_store_type();
    let client_servers = vec![disabled_http_server("client_only")];

    // -- Exec
    let (runtime, mcp_connect) = build_acp_runtime(make_params(
        temp.path().to_path_buf(),
        config_path,
        client_servers,
        store,
    ))
    .await
    .map_err(|e| format!("should build runtime: {e:?}"))?;

    // -- Check: the connect is pending on its channel while the session is built,
    // and the projection seeds the configured server before any batch lands.
    assert!(
        mcp_connect.is_some(),
        "a configured server must spawn a connect"
    );
    let projection = runtime.mcp_lifecycle_projection();
    let row = projection
        .first()
        .ok_or("the projection must seed the configured server")?;
    assert_eq!(row.name, "client_only");
    assert!(
        !row.connected,
        "the row must seed unconnected: the connect has not answered yet"
    );
    Ok(())
}
