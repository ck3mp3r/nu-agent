//! The switch path's read of the models.dev cache file: the rows the file
//! carries are the ones a switch resolves and the next build prices against.

use super::*;

// ---------------------------------------------------------------------------
// The switch path reads the models.dev cache fresh
// ---------------------------------------------------------------------------

/// WHEN a model switch starts and the cache file holds a `large` row with
/// context 9_999, THE switch path SHALL install the fresh cache on success.
///
/// The held snapshot lists `large` at 2_000 and carries a `small` row too, so
/// the installed cache is the file's and nothing of the held one: the row the
/// next build prices against is the file's own.
#[tokio::test]
async fn test_switch_model_reads_fresh_cache() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let mut fixture = fixture_with_two_limits()?;
    write_fresh_large_cache(&fixture, 9_999)?;

    // -- Exec
    let (identity, max_tokens) = fixture
        .runtime
        .switch_model("ollama/large")
        .await
        .map_err(|e| format!("the switch must succeed: {e}"))?;

    // -- Check
    assert_eq!(identity, "ollama/large");
    assert_eq!(fixture.runtime.model(), "large");
    let cache = installed_cache(&fixture)?;
    let row = cache
        .get_spec("ollama", "large")
        .ok_or("the installed cache must carry the large row")?;
    assert_eq!(
        row.limit.context, 9_999,
        "the installed cache must be the file's"
    );
    assert!(
        cache.get_spec("ollama", "small").is_none(),
        "the fresh cache replaces the held one: it carries no small row"
    );
    assert_eq!(
        max_tokens,
        Some(9_999),
        "the switch resolves the window of the row the file carries"
    );
    let logged = warnings();
    assert!(
        logged.is_empty(),
        "a clean read logs no warning: {logged:?}"
    );
    Ok(())
}

/// WHEN the cache file is missing at switch time, THE switch path SHALL succeed
/// against the held snapshot and SHALL log no warning.
#[tokio::test]
async fn test_switch_model_missing_cache_keeps_snapshot() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let mut fixture = fixture_with_two_limits()?;

    // -- Exec
    let (identity, max_tokens) = fixture
        .runtime
        .switch_model("ollama/large")
        .await
        .map_err(|e| format!("the switch must succeed: {e}"))?;

    // -- Check
    assert_eq!(identity, "ollama/large");
    assert_eq!(
        installed_cache(&fixture)?,
        two_limit_cache(),
        "a missing file keeps the held snapshot"
    );
    assert_eq!(max_tokens, Some(2_000));
    let logged = warnings();
    assert!(
        logged.is_empty(),
        "a missing file logs no warning: {logged:?}"
    );
    Ok(())
}

/// WHEN the cache path names a directory, THE switch path SHALL log one warning
/// naming the refresh, keep the held snapshot, and succeed.
#[tokio::test]
async fn test_switch_model_io_error_keeps_snapshot() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let mut fixture = fixture_with_two_limits()?;
    std::fs::create_dir(fixture.runtime.paths().models_cache_path.as_path())?;

    // -- Exec
    let (identity, _) = fixture
        .runtime
        .switch_model("ollama/large")
        .await
        .map_err(|e| format!("the switch must succeed: {e}"))?;

    // -- Check
    assert_eq!(identity, "ollama/large");
    assert_eq!(
        installed_cache(&fixture)?,
        two_limit_cache(),
        "an unreadable file keeps the held snapshot"
    );
    let logged = warnings();
    assert_eq!(
        logged.len(),
        1,
        "one warning names the failed refresh: {logged:?}"
    );
    assert!(
        logged[0].contains("failed to refresh the models cache for the switch"),
        "the warning names the refresh: {logged:?}"
    );
    Ok(())
}

/// WHEN the cache file is unparseable, THE switch path SHALL log one warning
/// naming the refresh, keep the held snapshot, and succeed.
#[tokio::test]
async fn test_switch_model_parse_error_keeps_snapshot() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let mut fixture = fixture_with_two_limits()?;
    std::fs::write(fixture.runtime.paths().models_cache_path.as_path(), "{")?;

    // -- Exec
    let (identity, _) = fixture
        .runtime
        .switch_model("ollama/large")
        .await
        .map_err(|e| format!("the switch must succeed: {e}"))?;

    // -- Check
    assert_eq!(identity, "ollama/large");
    assert_eq!(
        installed_cache(&fixture)?,
        two_limit_cache(),
        "an unparseable file keeps the held snapshot"
    );
    let logged = warnings();
    assert_eq!(
        logged.len(),
        1,
        "one warning names the failed refresh: {logged:?}"
    );
    assert!(
        logged[0].contains("failed to refresh the models cache for the switch"),
        "the warning names the refresh: {logged:?}"
    );
    Ok(())
}

/// THE switch error behavior for an unresolvable model spec SHALL be unchanged:
/// the resolver's error travels out and the active config stays as it was.
#[tokio::test]
async fn test_switch_model_resolution_errors_unchanged() -> Result<()> {
    // -- Setup & Fixtures
    testing_logger::setup();
    let mut fixture = fixture_with_two_limits()?;

    // -- Exec
    let error = fixture
        .runtime
        .switch_model("nonsense")
        .await
        .err()
        .ok_or("a spec that names no provider must fail the switch")?;

    // -- Check
    assert_eq!(
        error,
        "Invalid model specification 'nonsense'. Expected 'provider/model' format"
    );
    assert_eq!(fixture.runtime.provider_name(), "mock");
    assert_eq!(fixture.runtime.model(), "mock-model");
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

/// Write a models.dev cache file at the fixture's cache path, holding one
/// `ollama` row for `large` with `context` as its context limit.
fn write_fresh_large_cache(fixture: &RuntimeFixture, context: u32) -> Result<()> {
    let cache = crate::config::ModelsCache {
        providers: HashMap::from([(
            "ollama".to_string(),
            ProviderSpec {
                id: "ollama".to_string(),
                name: "ollama".to_string(),
                env: Vec::new(),
                api: None,
                models: HashMap::from([cache_row("large", context, None)]),
            },
        )]),
    };
    std::fs::write(
        fixture.runtime.paths().models_cache_path.as_path(),
        serde_json::to_string(&cache)?,
    )?;
    Ok(())
}

/// The models cache the fixture's provider holds in its startup snapshot.
fn installed_cache(fixture: &RuntimeFixture) -> Result<crate::config::ModelsCache> {
    let config = fixture
        .runtime
        .provider
        .startup_plugin_config()
        .ok_or("the fixture must hold a startup plugin config")?;
    config
        .models_cache
        .clone()
        .ok_or_else(|| "the fixture must hold a models cache".into())
}

/// Every warning record captured on this thread since the test set up, cleared
/// as it is read.
fn warnings() -> Vec<String> {
    let found = std::cell::RefCell::new(Vec::new());
    testing_logger::validate(|logs| {
        *found.borrow_mut() = logs
            .iter()
            .filter(|log| log.level == log::Level::Warn)
            .map(|log| log.body.clone())
            .collect();
    });
    found.into_inner()
}
