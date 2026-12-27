//! The directory walk: extension filter, skip tally, cap, cancel, and the tree
//! restriction.
//!
//! These run without a compiled grammar: a call pointed at a missing
//! `TREE_SITTER_DIR` turns every matched file into an unreadable skip.

use super::*;
use crate::bus::Bus;
use crate::tools::handler::ToolErrorKind;
use crate::tools::handler::builtin_tool::CancelProbe;
use agnt_kernel::bus::{CancelEvent, CancelTx};

use super::walk::{WalkOutcome, WalkTally, walk_language_files};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The walk keeps only files whose extension maps to the named language, counts
/// the unreadable ones, and skips the rest silently.
#[tokio::test]
#[serial_test::serial]
async fn walk_filters_by_extension_and_counts_unreadable() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn a() {}")?;
    std::fs::write(dir.path().join("b.txt"), "not code")?;
    std::fs::create_dir(dir.path().join("nested"))?;
    std::fs::write(dir.path().join("nested").join("d.rs"), "fn d() {}")?;
    let missing = dir.path().join("nonexistent-tree-sitter-dir");
    let previous = std::env::var_os("TREE_SITTER_DIR");
    unsafe { std::env::set_var("TREE_SITTER_DIR", &missing) };
    let stores = GrammarStores::default();
    let mut tally = WalkTally::capped(100);
    let mut parsed = 0;

    // -- Exec
    walk_language_files(
        &stores,
        dir.path(),
        "rust",
        &mut tally,
        &mut || false,
        |_, _, _, _| parsed += 1,
    );
    match previous {
        Some(v) => unsafe { std::env::set_var("TREE_SITTER_DIR", v) },
        None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
    }

    // -- Check
    assert_eq!(parsed, 0, "without a grammar no file parses");
    assert_eq!(tally.files, 0);
    assert_eq!(
        tally.unreadable, 2,
        "the two .rs files are the only candidates; .txt is no candidate"
    );
    assert!(!tally.truncated);
    Ok(())
}

/// A `.gitignore` file outside a git repository hides the file it lists from the
/// walk: one `.rs` file is a candidate, not two.
#[tokio::test]
#[serial_test::serial]
async fn walk_honors_a_gitignore_outside_a_repository() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("kept.rs"), "fn kept() {}")?;
    std::fs::write(dir.path().join("ignored.rs"), "fn ignored() {}")?;
    std::fs::write(dir.path().join(".gitignore"), "ignored.rs\n")?;
    let missing = dir.path().join("nonexistent-tree-sitter-dir");
    let previous = std::env::var_os("TREE_SITTER_DIR");
    unsafe { std::env::set_var("TREE_SITTER_DIR", &missing) };
    let stores = GrammarStores::default();
    let mut tally = WalkTally::capped(100);

    // -- Exec
    walk_language_files(
        &stores,
        dir.path(),
        "rust",
        &mut tally,
        &mut || false,
        |_, _, _, _| {},
    );
    match previous {
        Some(v) => unsafe { std::env::set_var("TREE_SITTER_DIR", v) },
        None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
    }

    // -- Check
    assert_eq!(tally.files, 0, "without a grammar no file parses");
    assert_eq!(
        tally.unreadable, 1,
        "the ignore file hides the second .rs file"
    );
    Ok(())
}

/// The cap stops the walk before the first file and reports the stop.
#[tokio::test]
async fn walk_stops_at_the_cap_before_reading_a_file() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn a() {}")?;
    let stores = GrammarStores::default();
    let mut tally = WalkTally::capped(0);
    let mut parsed = 0;

    // -- Exec
    let outcome = walk_language_files(
        &stores,
        dir.path(),
        "rust",
        &mut tally,
        &mut || false,
        |_, _, _, _| parsed += 1,
    );

    // -- Check
    assert_eq!(parsed, 0, "a zero cap leaves no file to read");
    assert_eq!(tally.unreadable, 0);
    assert!(tally.truncated);
    assert!(
        matches!(outcome, WalkOutcome::Finished),
        "the cap ends the walk with a truncated answer, not a cancel"
    );
    Ok(())
}

/// The cancel probe is not a replay: it sees a request published after the walk
/// subscribed, and not one published before.
#[tokio::test]
async fn cancel_probe_reports_a_request_published_after_its_subscription() -> Result<()> {
    // -- Setup & Fixtures
    let cancel = CancelTx::new("test", 8);
    // A receiver the first request reaches, so the channel has a subscriber.
    let _keep = cancel.subscribe();
    cancel
        .send(CancelEvent::Requested)
        .await
        .map_err(|e| format!("cancel must publish: {e:?}"))?;
    let probe = CancelProbe::new(&cancel);

    // -- Exec & Check
    assert!(
        !probe.stop(),
        "a request published before the subscription is not replayed"
    );
    cancel
        .send(CancelEvent::Requested)
        .await
        .map_err(|e| format!("cancel must publish: {e:?}"))?;
    assert!(
        probe.stop(),
        "a request published after the subscription must stop the walk"
    );
    Ok(())
}

/// A walk whose probe already saw a cancel stops before the first file: no file
/// parses and the tally reports the stop.
#[tokio::test]
async fn walk_stops_on_a_cancel_before_the_first_file() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn a() {}")?;
    std::fs::write(dir.path().join("b.rs"), "fn b() {}")?;
    let bus = Bus::default();
    let probe = CancelProbe::new(bus.cancel());
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|e| format!("cancel must publish: {e:?}"))?;
    let stores = GrammarStores::default();
    let mut tally = WalkTally::capped(100);
    let mut parsed = 0;

    // -- Exec
    let outcome = walk_language_files(
        &stores,
        dir.path(),
        "rust",
        &mut tally,
        &mut || probe.stop(),
        |_, _, _, _| parsed += 1,
    );

    // -- Check
    assert_eq!(parsed, 0, "a stopped walk parses no file");
    assert_eq!(tally.files, 0, "a stopped walk counts no parsed file");
    assert_eq!(tally.unreadable, 0, "a stopped walk reads no file");
    assert!(tally.truncated, "a stop marks the tally truncated");
    assert!(
        matches!(outcome, WalkOutcome::Cancelled),
        "a stop answers the cancel signal"
    );
    Ok(())
}

/// A directory call whose probe already saw a cancel answers `Cancelled` in
/// every row mode, never a truncated answer.
#[tokio::test]
#[serial_test::serial]
async fn directory_call_answers_cancelled_on_a_published_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn alpha() {}\n")?;
    let root = dir.path().to_str().ok_or("temp path must be UTF-8")?;
    let missing = dir.path().join("nonexistent-tree-sitter-dir");
    let previous = std::env::var_os("TREE_SITTER_DIR");
    unsafe { std::env::set_var("TREE_SITTER_DIR", &missing) };
    let bus = Bus::default();
    let probe = CancelProbe::new(bus.cancel());
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|e| format!("cancel must publish: {e:?}"))?;
    let stores = GrammarStores::default();
    let modes = [
        serde_json::json!({"mode": "query", "path": root, "language": "rust", "query": "(function_item)"}),
        serde_json::json!({"mode": "nodes", "path": root, "language": "rust", "node_type": "function_item"}),
        serde_json::json!({"mode": "refs", "path": root, "language": "rust", "name": "alpha"}),
        serde_json::json!({"mode": "outline", "path": root, "language": "rust"}),
        serde_json::json!({"mode": "definitions", "path": root, "language": "rust"}),
    ];

    // -- Exec
    let outcomes: Vec<_> = modes
        .iter()
        .map(|args| AstTool::run(args, dir.path(), &probe, &stores))
        .collect();
    match previous {
        Some(v) => unsafe { std::env::set_var("TREE_SITTER_DIR", v) },
        None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
    }

    // -- Check
    for (args, outcome) in modes.iter().zip(outcomes) {
        let mode = args["mode"].as_str().ok_or("mode must be a string")?;
        let err = outcome
            .err()
            .ok_or_else(|| format!("mode {mode} must not answer a truncated result"))?;
        assert_eq!(err.kind, ToolErrorKind::Cancelled, "mode {mode}: {err:?}");
    }
    Ok(())
}

/// A single-file `tree` call whose probe already saw a cancel answers
/// `Cancelled`, never a tree.
#[tokio::test]
#[serial_test::serial]
async fn tree_call_answers_cancelled_on_a_published_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("a.rs");
    std::fs::write(&file, "fn alpha() {}\n")?;
    let missing = dir.path().join("nonexistent-tree-sitter-dir");
    let previous = std::env::var_os("TREE_SITTER_DIR");
    unsafe { std::env::set_var("TREE_SITTER_DIR", &missing) };
    let bus = Bus::default();
    let probe = CancelProbe::new(bus.cancel());
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|e| format!("cancel must publish: {e:?}"))?;
    let stores = GrammarStores::default();
    let args = serde_json::json!({
        "mode": "tree",
        "path": file.to_str().ok_or("temp path must be UTF-8")?,
        "language": "rust"
    });

    // -- Exec
    let outcome = AstTreeTool::run(&args, dir.path(), &probe, &stores);
    match previous {
        Some(v) => unsafe { std::env::set_var("TREE_SITTER_DIR", v) },
        None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
    }

    // -- Check
    let err = outcome
        .err()
        .ok_or("a pre-canceled tree call must not answer a tree")?;
    assert_eq!(err.kind, ToolErrorKind::Cancelled, "{err:?}");
    Ok(())
}

/// A directory answer reports the parsed and unreadable file counts even when no
/// file parses.
#[tokio::test]
#[serial_test::serial]
async fn query_over_a_directory_reports_files_and_unreadable() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("a.rs"), "fn a() {}")?;
    std::fs::write(dir.path().join("b.py"), "x = 1")?;
    let missing = dir.path().join("nonexistent-tree-sitter-dir");
    let previous = std::env::var_os("TREE_SITTER_DIR");
    unsafe { std::env::set_var("TREE_SITTER_DIR", &missing) };
    let stores = GrammarStores::default();
    let args = serde_json::json!({
        "mode": "query",
        "path": dir.path().to_str().ok_or("temp path must be UTF-8")?,
        "language": "rust",
        "query": "(function_item)"
    });

    // -- Exec
    let result = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    );
    match previous {
        Some(v) => unsafe { std::env::set_var("TREE_SITTER_DIR", v) },
        None => unsafe { std::env::remove_var("TREE_SITTER_DIR") },
    }
    let found = result
        .map_err(|e| format!("query must answer: {e:?}"))?
        .as_json()
        .cloned()
        .ok_or("the tool must answer with one JSON block")?;

    // -- Check
    assert_eq!(found["files"], 0);
    assert_eq!(found["unreadable"], 1, "only the .rs file is a candidate");
    assert_eq!(found["truncated"], false);
    assert_eq!(found["matches"].as_array().map(Vec::len), Some(0));
    Ok(())
}

/// Mode tree reads one file: a directory names the restriction.
#[tokio::test]
async fn tree_over_a_directory_names_the_restriction() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let args = serde_json::json!({
        "mode": "tree",
        "path": dir.path().to_str().ok_or("temp path must be UTF-8")?,
        "language": "rust"
    });
    let stores = GrammarStores::default();

    // -- Exec
    let err = AstTool::run(
        &args,
        dir.path(),
        &CancelProbe::new(&CancelTx::new("test", 8)),
        &stores,
    )
    .err()
    .ok_or("a directory path must fail mode tree")?;

    // -- Check
    assert_eq!(err.kind, ToolErrorKind::InvalidArgs);
    assert!(
        err.message.contains("is a directory") && err.message.contains("mode tree"),
        "the error must name the restriction: {}",
        err.message
    );
    Ok(())
}
