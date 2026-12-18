//! Secrets file format: version marker, version-1 decode, unknown-format errors.

use crate::config::vault::VaultBackend;

use super::FileBackend;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

#[test]
fn test_file_backend_set_writes_version_marker() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    let backend = FileBackend::new(path.clone());

    // -- Exec
    backend.set("provider:openai", "sk-test")?;
    let raw = std::fs::read_to_string(&path)?;
    let written: serde_json::Value = serde_json::from_str(&raw)?;

    // -- Check
    assert_eq!(
        written.get("version").and_then(serde_json::Value::as_u64),
        Some(1),
        "the written file carries format version 1, got: {raw}"
    );
    assert_eq!(
        written
            .get("entries")
            .and_then(|entries| entries.get("provider:openai"))
            .and_then(serde_json::Value::as_str),
        Some("sk-test"),
        "the entry map holds the stored value, got: {raw}"
    );
    Ok(())
}

#[test]
fn test_file_backend_get_reads_markerless_file_as_version_1() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    std::fs::write(&path, r#"{"provider:openai":"sk-markerless"}"#)?;
    let backend = FileBackend::new(path);

    // -- Exec
    let fetched = backend.get("provider:openai")?;

    // -- Check
    assert_eq!(
        fetched.as_deref(),
        Some("sk-markerless"),
        "a marker-less file decodes as format version 1"
    );
    Ok(())
}

#[test]
fn test_file_backend_get_reads_version_marker_1() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    std::fs::write(
        &path,
        r#"{"version":1,"entries":{"provider:openai":"sk-versioned"}}"#,
    )?;
    let backend = FileBackend::new(path);

    // -- Exec
    let fetched = backend.get("provider:openai")?;

    // -- Check
    assert_eq!(fetched.as_deref(), Some("sk-versioned"));
    Ok(())
}

#[test]
fn test_file_backend_set_keeps_version_marker_on_read() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    let backend = FileBackend::new(path.clone());
    backend.set("key1", "val1")?;

    // -- Exec
    backend.set("key2", "val2")?;
    let listed = backend.list()?;

    // -- Check
    assert_eq!(
        listed.len(),
        2,
        "a rewritten versioned file keeps its entries"
    );
    Ok(())
}

#[test]
fn test_file_backend_delete_keeps_version_marker() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    let backend = FileBackend::new(path.clone());
    backend.set("key1", "val1")?;
    backend.set("key2", "val2")?;

    // -- Exec
    backend.delete("key1")?;
    let raw = std::fs::read_to_string(&path)?;
    let written: serde_json::Value = serde_json::from_str(&raw)?;

    // -- Check
    assert_eq!(
        written.get("version").and_then(serde_json::Value::as_u64),
        Some(1),
        "the rewritten file still carries the marker, got: {raw}"
    );
    let entries = written
        .get("entries")
        .ok_or("the rewritten file carries an entry map")?;
    assert!(entries.get("key1").is_none(), "the deleted key is gone");
    assert_eq!(
        entries.get("key2").and_then(serde_json::Value::as_str),
        Some("val2"),
        "the remaining key survives, got: {raw}"
    );
    Ok(())
}

#[test]
fn test_file_backend_get_unknown_version_reports_path_and_version() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    std::fs::write(&path, r#"{"version":99,"entries":{}}"#)?;
    let backend = FileBackend::new(path.clone());

    // -- Exec
    let error = backend
        .get("provider:openai")
        .err()
        .ok_or("an unknown format version must fail the read")?;

    // -- Check
    let rendered = error.to_string();
    assert!(
        rendered.contains(&path.display().to_string()),
        "the error names the file path, got: {rendered}"
    );
    assert!(
        rendered.contains("99"),
        "the error names the version found, got: {rendered}"
    );
    assert!(
        rendered.contains("delete or reset"),
        "the error names the recovery action, got: {rendered}"
    );
    Ok(())
}

#[test]
fn test_file_backend_list_unknown_shape_reports_path_and_recovery() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    std::fs::write(
        &path,
        r#"{"secrets":{"ollama-cloud":{"type":"ApiKey","key":"redacted-key"}}}"#,
    )?;
    let backend = FileBackend::new(path.clone());

    // -- Exec
    let error = backend
        .list()
        .err()
        .ok_or("a file of no known shape must fail the read")?;

    // -- Check
    let rendered = error.to_string();
    assert!(
        rendered.contains(&path.display().to_string()),
        "the error names the file path, got: {rendered}"
    );
    assert!(
        rendered.contains("secrets"),
        "the error names the top-level keys found, got: {rendered}"
    );
    assert!(
        rendered.contains("delete or reset"),
        "the error names the recovery action, got: {rendered}"
    );
    assert!(
        !rendered.contains("redacted-key"),
        "the error never echoes a stored value, got: {rendered}"
    );
    Ok(())
}

#[test]
fn test_file_backend_set_unknown_shape_fails_and_keeps_file() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    let original = r#"{"secrets":{"ollama-cloud":{"type":"ApiKey","key":"redacted-key"}}}"#;
    std::fs::write(&path, original)?;
    let backend = FileBackend::new(path.clone());

    // -- Exec
    let error = backend
        .set("provider:openai", "sk-new")
        .err()
        .ok_or("a write on a file of no known shape must fail")?;

    // -- Check
    let rendered = error.to_string();
    assert!(
        rendered.contains(&path.display().to_string()),
        "the error names the file path, got: {rendered}"
    );
    assert_eq!(
        std::fs::read_to_string(&path)?,
        original,
        "a failed write leaves the file untouched"
    );
    Ok(())
}

#[test]
fn test_file_backend_get_invalid_json_reports_path_and_recovery() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::TempDir::new()?;
    let path = dir.path().join("secrets.json");
    std::fs::write(&path, "not json at all")?;
    let backend = FileBackend::new(path.clone());

    // -- Exec
    let error = backend
        .get("provider:openai")
        .err()
        .ok_or("an unparsable file must fail the read")?;

    // -- Check
    let rendered = error.to_string();
    assert!(
        rendered.contains(&path.display().to_string()),
        "the error names the file path, got: {rendered}"
    );
    assert!(
        rendered.contains("delete or reset"),
        "the error names the recovery action, got: {rendered}"
    );
    Ok(())
}

// endregion: --- Tests
