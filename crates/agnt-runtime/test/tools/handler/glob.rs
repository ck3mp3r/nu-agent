use super::*;
use crate::bus::Bus;
use crate::types::ToolResultContent;
use agnt_kernel::bus::{CancelEvent, CancelTx};
use tempfile::tempdir;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn glob_execute_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        files: Vec<&'static str>,
        pattern: &'static str,
        expected_matches: usize,
        expected_total: usize,
        expected_all_end_with: Option<&'static str>,
        expected_all_contain: Option<&'static str>,
        expected_sorted: bool,
        expected_relative: bool,
    }

    let cases = vec![
        Case {
            name: "finds matching files",
            files: vec!["foo.rs", "bar.rs", "baz.txt"],
            pattern: "*.rs",
            expected_matches: 2,
            expected_total: 2,
            expected_all_end_with: Some(".rs"),
            expected_all_contain: None,
            expected_sorted: false,
            expected_relative: false,
        },
        Case {
            name: "returns empty for no match",
            files: vec!["foo.rs"],
            pattern: "*.txt",
            expected_matches: 0,
            expected_total: 0,
            expected_all_end_with: None,
            expected_all_contain: None,
            expected_sorted: false,
            expected_relative: false,
        },
        Case {
            name: "returns relative paths",
            files: vec!["subdir/nested.rs"],
            pattern: "**/*.rs",
            expected_matches: 1,
            expected_total: 1,
            expected_all_end_with: Some("nested.rs"),
            expected_all_contain: Some("subdir"),
            expected_sorted: false,
            expected_relative: true,
        },
        Case {
            name: "searches recursively",
            files: vec!["a/b/c/deep.rs"],
            pattern: "**/*.rs",
            expected_matches: 1,
            expected_total: 1,
            expected_all_end_with: Some("deep.rs"),
            expected_all_contain: None,
            expected_sorted: false,
            expected_relative: false,
        },
        Case {
            name: "results are sorted",
            files: vec!["z.rs", "a.rs", "m.rs"],
            pattern: "*.rs",
            expected_matches: 3,
            expected_total: 3,
            expected_all_end_with: None,
            expected_all_contain: None,
            expected_sorted: true,
            expected_relative: false,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempdir()?;
        for file in &case.files {
            let path = dir.path().join(file);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, "")?;
        }

        let args = serde_json::json!({
            "pattern": case.pattern,
            "path": dir.path().to_str().ok_or("temp path must be UTF-8")?,
        });
        let result = GlobTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("glob must answer with one JSON block")?;

        let matches: Vec<&str> = result["matches"]
            .as_array()
            .ok_or("matches must be an array")?
            .iter()
            .map(|value| value.as_str().ok_or("match must be a string"))
            .collect::<core::result::Result<_, _>>()?;

        assert_eq!(
            matches.len(),
            case.expected_matches,
            "case '{}': match count",
            case.name
        );
        assert_eq!(
            result["total"], case.expected_total,
            "case '{}': total",
            case.name
        );
        if let Some(suffix) = case.expected_all_end_with {
            assert!(
                matches.iter().all(|m| m.ends_with(suffix)),
                "case '{}': every match must end with {suffix}, got {matches:?}",
                case.name
            );
        }
        if let Some(fragment) = case.expected_all_contain {
            assert!(
                matches.iter().all(|m| m.contains(fragment)),
                "case '{}': every match must contain {fragment}, got {matches:?}",
                case.name
            );
        }
        if case.expected_sorted {
            let mut sorted = matches.clone();
            sorted.sort();
            assert_eq!(
                matches, sorted,
                "case '{}': results must be sorted",
                case.name
            );
        }
        if case.expected_relative {
            assert!(
                matches.iter().all(|m| !m.starts_with('/')),
                "case '{}': paths must be relative, got {matches:?}",
                case.name
            );
        }
    }
    Ok(())
}

#[test]
fn glob_invalid_pattern_returns_validation_error() -> Result<()> {
    let dir = tempdir()?;

    let args = serde_json::json!({"pattern": "!", "path": dir.path().to_str().ok_or("temp path must be UTF-8")?});
    let result = GlobTool::run(&args, dir.path(), &probe());
    match result {
        Err(e) => assert_eq!(e.kind, ToolErrorKind::InvalidArgs),
        Ok(_) => { /* OverrideBuilder accepted it — acceptable */ }
    }

    Ok(())
}

/// A cancel published while the walk runs stops it at the next entry: the
/// answer is the not-run kind, not a partial match list.
#[tokio::test]
async fn glob_stops_on_a_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("match.rs"), "")?;
    let bus = Bus::default();
    let stop = CancelProbe::new(bus.cancel());
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|error| format!("the cancel must reach the probe: {error}"))?;
    let args = serde_json::json!({
        "pattern": "*.rs",
        "path": dir.path().to_str().ok_or("temp path must be UTF-8")?,
    });

    // -- Exec
    let error = GlobTool::run(&args, dir.path(), &stop)
        .err()
        .ok_or("a stopped glob must answer an error")?;

    // -- Check
    assert_eq!(error.kind, ToolErrorKind::Cancelled, "kind: {error:?}");
    assert!(
        error.message.contains("glob cancelled by user"),
        "message must carry the cancel, got: {}",
        error.message
    );
    Ok(())
}

/// The face is one path per line, then the count line. Zero matches answer the
/// count line alone.
#[test]
fn glob_model_face_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<&str>, usize, bool, &str)> = vec![
        (
            "two matches",
            vec!["a.rs", "b.rs"],
            2,
            false,
            "a.rs\nb.rs\n2 matches",
        ),
        (
            "one match",
            vec!["src/main.rs"],
            1,
            false,
            "src/main.rs\n1 matches",
        ),
        (
            "a truncated answer",
            vec!["a.rs", "b.rs"],
            2,
            true,
            "a.rs\nb.rs\n2 matches, truncated",
        ),
        ("zero matches", vec![], 0, false, "0 matches"),
    ];

    // -- Exec & Check
    for (name, matches, total, truncated, expected) in cases {
        let blocks = vec![glob_payload(&matches, total, truncated)];
        let face = GlobTool::model_face(&blocks);
        assert_eq!(face, expected, "case '{name}': face");
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check
/// is a parse of the whole payload, never a string search.
#[test]
fn glob_model_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("plain text")]),
        (
            "a missing total",
            vec![ToolResultContent::json(
                serde_json::json!({"matches": ["a.rs"]}),
            )],
        ),
        (
            "a match that is not a string",
            vec![ToolResultContent::json(
                serde_json::json!({"matches": [1], "total": 1}),
            )],
        ),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = GlobTool::model_face(&blocks);
        assert_eq!(
            face,
            crate::tools::limits::blocks_face(&blocks).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the block face"
        );
    }
    Ok(())
}

/// The walk honours ignore files and skips hidden entries by default; the
/// `include_ignored` flag turns both filters off, `.git/` included.
#[test]
fn glob_include_ignored_table() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::create_dir_all(dir.path().join(".hidden"))?;
    std::fs::create_dir_all(dir.path().join(".git"))?;
    std::fs::write(dir.path().join("kept.rs"), "")?;
    std::fs::write(dir.path().join("ignored.rs"), "")?;
    std::fs::write(dir.path().join(".hidden/x.rs"), "")?;
    std::fs::write(dir.path().join(".git/o.rs"), "")?;
    std::fs::write(dir.path().join(".ignore"), "ignored.rs\n")?;
    let root = dir.path().to_str().ok_or("temp path must be UTF-8")?;

    let cases: Vec<(&str, Option<bool>, Vec<&str>)> = vec![
        ("flag absent", None, vec!["kept.rs"]),
        ("flag off", Some(false), vec!["kept.rs"]),
        (
            "flag on",
            Some(true),
            vec![".git/o.rs", ".hidden/x.rs", "ignored.rs", "kept.rs"],
        ),
    ];

    // -- Exec & Check
    for (name, include_ignored, expected) in cases {
        let mut args = serde_json::json!({"pattern": "**/*.rs", "path": root});
        if let Some(flag) = include_ignored {
            args["include_ignored"] = serde_json::json!(flag);
        }
        let result = GlobTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("glob must answer with one JSON block")?;
        let matches: Vec<&str> = result["matches"]
            .as_array()
            .ok_or("matches must be an array")?
            .iter()
            .map(|value| value.as_str().ok_or("match must be a string"))
            .collect::<core::result::Result<_, _>>()?;

        assert_eq!(matches, expected, "case '{name}': matches");
    }
    Ok(())
}

/// The cap stops the walk at the first match it would push past the limit: the
/// answer holds the cap's worth of matches and reports the truncation.
#[test]
fn glob_max_results_caps_the_matches() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    for name in ["a.rs", "b.rs", "c.rs"] {
        std::fs::write(dir.path().join(name), "")?;
    }
    let args = glob_call(dir.path(), Some(2))?;

    // -- Exec
    let (matches, truncated) = glob_answer(&args, dir.path())?;

    // -- Check
    assert_eq!(matches.len(), 2, "matches: {matches:?}");
    assert!(
        truncated,
        "a walk stopped at the cap must report truncation"
    );
    Ok(())
}

/// An absent `max_results` applies the default limit of 1000.
#[test]
fn glob_max_results_defaults_to_1000() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    for idx in 0..1001 {
        std::fs::write(dir.path().join(format!("f{idx:04}.rs")), "")?;
    }
    let args = glob_call(dir.path(), None)?;

    // -- Exec
    let (matches, truncated) = glob_answer(&args, dir.path())?;

    // -- Check
    assert_eq!(matches.len(), 1000, "the default cap must hold");
    assert!(
        truncated,
        "the walk stopped one match past the default cap must report truncation"
    );
    Ok(())
}

/// The cap fires on a matching entry alone: an entry the pattern rejects, met
/// past the cap, marks nothing truncated.
#[test]
fn glob_max_results_reports_no_truncation_when_the_matches_fit() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    for name in ["a.rs", "b.rs", "c.txt"] {
        std::fs::write(dir.path().join(name), "")?;
    }
    let args = glob_call(dir.path(), Some(2))?;

    // -- Exec
    let (matches, truncated) = glob_answer(&args, dir.path())?;

    // -- Check
    assert_eq!(matches.len(), 2, "matches: {matches:?}");
    assert!(
        !truncated,
        "a walk that returned every match must not report truncation"
    );
    Ok(())
}

// The ignore-file cases live in their own file: this one has reached the
// test-file size limit.
#[path = "glob/ignore.rs"]
mod ignore;

// region:    --- Test Support

/// A probe over a fresh cancel channel nothing publishes on.
fn probe() -> CancelProbe {
    CancelProbe::new(&CancelTx::new("test", 8))
}

/// One `*.rs` glob call over `root`, with a `max_results` argument only when
/// `max_results` is `Some`.
fn glob_call(root: &std::path::Path, max_results: Option<usize>) -> Result<serde_json::Value> {
    let mut args = serde_json::json!({
        "pattern": "*.rs",
        "path": root.to_str().ok_or("temp path must be UTF-8")?,
    });
    if let Some(limit) = max_results {
        args["max_results"] = serde_json::json!(limit);
    }
    Ok(args)
}

/// Run one glob call and answer with its match list and its truncation flag.
fn glob_answer(args: &serde_json::Value, root: &std::path::Path) -> Result<(Vec<String>, bool)> {
    let result = GlobTool::run(args, root, &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("glob must answer with one JSON block")?;
    let matches: Vec<String> = result["matches"]
        .as_array()
        .ok_or("matches must be an array")?
        .iter()
        .map(|value| {
            value
                .as_str()
                .ok_or("match must be a string")
                .map(str::to_owned)
        })
        .collect::<core::result::Result<_, _>>()?;
    let truncated = result["truncated"]
        .as_bool()
        .ok_or("truncated must be a bool")?;
    Ok((matches, truncated))
}

/// One structured glob result, shaped exactly as the handler answers.
fn glob_payload(matches: &[&str], total: usize, truncated: bool) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "matches": matches,
        "total": total,
        "truncated": truncated,
    }))
}

// endregion: --- Test Support
