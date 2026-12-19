//! The branch watcher keeps every watchable ref target when one target's
//! parent directory cannot be watched.

use std::fs;
use std::sync::{Mutex, Once};

use notify::Watcher;
use tokio::sync::mpsc;

use crate::runtime::branch_watcher::spawn_branch_watcher;
use crate::runtime::status::test::init_repo_with_branch;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN one target's parent directory cannot be watched, THE watcher SHALL
/// register the remaining parents, log the skipped directory with the notify
/// error, and return `Ok`.
#[test]
fn test_branch_watcher_keeps_watchable_targets_when_one_parent_is_missing() -> Result<()> {
    // -- Setup & Fixtures: the repo's own ref targets next to one target whose
    // parent directory does not exist — the shape an empty `.git/refs/heads/fix`
    // directory gave the watcher at diagnosis.
    capture_logs();
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    init_repo_with_branch(&repo, "branch-one")?;

    let git_dir = repo.join(".git");
    let absent_parent = git_dir.join("refs").join("heads").join("absent-namespace");
    let targets = vec![
        git_dir.join("HEAD"),
        git_dir.join("packed-refs"),
        absent_parent.join("branch"),
    ];
    let (tx, _rx) = mpsc::channel(8);

    // -- Exec
    let mut watcher = spawn_branch_watcher(targets, tx)
        .map_err(|e| format!("the watchable parents must still be watched: {e}"))?;

    // -- Check: the parent both watchable targets share is registered, and
    // registered once — its two targets must not watch it twice.
    watcher
        .unwatch(&git_dir)
        .map_err(|e| format!("the watchable parent must be registered: {e}"))?;
    assert!(
        watcher.unwatch(&git_dir).is_err(),
        "the shared parent must be registered exactly once"
    );

    // -- Check: the missing parent is not registered.
    assert!(
        watcher.unwatch(&absent_parent).is_err(),
        "a parent that failed to watch must not be registered"
    );

    // -- Check: one warn line names the skipped directory and the notify error.
    let skipped = absent_parent.display().to_string();
    let logged = CAPTURED.lock().map_err(|e| format!("{e:?}"))?.clone();
    let warn_line = logged
        .iter()
        .find(|line| line.contains(&skipped))
        .ok_or_else(|| format!("the skipped directory must be logged, got: {logged:?}"))?
        .clone();
    assert!(
        warn_line.contains("No path was found"),
        "the warn line must carry the notify error, got: {warn_line}"
    );
    Ok(())
}

/// WHEN every target's parent directory cannot be watched, THE call SHALL
/// return `Err` naming the failed directories.
#[test]
fn test_branch_watcher_errors_when_every_parent_fails() -> Result<()> {
    // -- Setup & Fixtures: no watchable target at all.
    let temp_dir =
        tempfile::TempDir::new().map_err(|e| format!("failed to create temp dir: {e}"))?;
    let repo = temp_dir.path().join("repo");
    fs::create_dir_all(&repo).map_err(|e| format!("failed to create dir: {e}"))?;
    let absent_a = repo.join("absent-a");
    let absent_b = repo.join("absent-b");
    let targets = vec![absent_a.join("HEAD"), absent_b.join("packed-refs")];
    let (tx, _rx) = mpsc::channel(8);

    // -- Exec
    let result = spawn_branch_watcher(targets, tx);

    // -- Check: the call fails, and its message names every failed directory.
    let Err(error) = result else {
        return Err("a call with no watchable parent must fail".into());
    };
    for absent in [&absent_a, &absent_b] {
        assert!(
            error.contains(&absent.display().to_string()),
            "the failure message must name {}, got: {error}",
            absent.display()
        );
    }
    Ok(())
}

// region:    --- Test Support

/// The log lines every `CaptureLogger` record lands in.
static CAPTURED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A logger that keeps the records a test asserts on.
struct CaptureLogger;

impl log::Log for CaptureLogger {
    fn enabled(&self, _metadata: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if let Ok(mut logs) = CAPTURED.lock() {
            logs.push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

/// Install [`CaptureLogger`] once per test binary and clear the buffer.
fn capture_logs() {
    static SETUP: Once = Once::new();
    SETUP.call_once(|| {
        let _ = log::set_boxed_logger(Box::new(CaptureLogger));
        log::set_max_level(log::LevelFilter::Warn);
    });
    if let Ok(mut logs) = CAPTURED.lock() {
        logs.clear();
    }
}

// endregion: --- Test Support
