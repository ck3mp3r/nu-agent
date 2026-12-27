use super::*;
use crate::bus::Bus;
use crate::types::ToolResultContent;
use agnt_kernel::bus::{CancelEvent, CancelTx};
use std::io::Write;
use tempfile::tempdir;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

const TEN_MATCH_LINES: &str = "match line 1\nmatch line 2\nmatch line 3\nmatch line 4\nmatch line 5\n\
     match line 6\nmatch line 7\nmatch line 8\nmatch line 9\nmatch line 10\n";

#[test]
fn grep_search_behavior_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        files: Vec<(&'static str, &'static str)>,
        args: serde_json::Value,
        expected_matches: usize,
        expected_total: Option<usize>,
        expected_truncated: bool,
        expected_file_suffix: Option<&'static str>,
        expected_first_line: Option<i64>,
        expected_first_content: Option<&'static str>,
    }

    let cases = vec![
        Case {
            name: "finds a literal match",
            files: vec![("foo.rs", "fn hello_world() {}\n")],
            args: serde_json::json!({"pattern": "hello_world"}),
            expected_matches: 1,
            expected_total: None,
            expected_truncated: false,
            expected_file_suffix: Some("foo.rs"),
            expected_first_line: Some(1),
            expected_first_content: Some("hello_world"),
        },
        Case {
            name: "returns empty when nothing matches",
            files: vec![("foo.rs", "fn unrelated() {}\n")],
            args: serde_json::json!({"pattern": "xyzzy_no_match"}),
            expected_matches: 0,
            expected_total: Some(0),
            expected_truncated: false,
            expected_file_suffix: None,
            expected_first_line: None,
            expected_first_content: None,
        },
        Case {
            name: "case sensitive search misses a different case",
            files: vec![("foo.rs", "Hello World\n")],
            args: serde_json::json!({"pattern": "hello world", "case_insensitive": false}),
            expected_matches: 0,
            expected_total: None,
            expected_truncated: false,
            expected_file_suffix: None,
            expected_first_line: None,
            expected_first_content: None,
        },
        Case {
            name: "case insensitive search matches a different case",
            files: vec![("foo.rs", "Hello World\n")],
            args: serde_json::json!({"pattern": "hello world", "case_insensitive": true}),
            expected_matches: 1,
            expected_total: None,
            expected_truncated: false,
            expected_file_suffix: None,
            expected_first_line: None,
            expected_first_content: None,
        },
        Case {
            name: "glob filter keeps only .rs files",
            files: vec![("foo.rs", "needle\n"), ("foo.txt", "needle\n")],
            args: serde_json::json!({"pattern": "needle", "glob": "*.rs"}),
            expected_matches: 1,
            expected_total: None,
            expected_truncated: false,
            expected_file_suffix: Some(".rs"),
            expected_first_line: None,
            expected_first_content: None,
        },
        Case {
            name: "glob filter keeps only .txt files",
            files: vec![("foo.rs", "needle\n"), ("foo.txt", "needle\n")],
            args: serde_json::json!({"pattern": "needle", "glob": "*.txt"}),
            expected_matches: 1,
            expected_total: None,
            expected_truncated: false,
            expected_file_suffix: Some(".txt"),
            expected_first_line: None,
            expected_first_content: None,
        },
        Case {
            name: "max_results caps the matches and sets truncated",
            files: vec![("foo.rs", TEN_MATCH_LINES)],
            args: serde_json::json!({"pattern": "match line", "max_results": 3}),
            expected_matches: 3,
            expected_total: None,
            expected_truncated: true,
            expected_file_suffix: None,
            expected_first_line: None,
            expected_first_content: None,
        },
        Case {
            name: "max_results above the match count leaves truncated false",
            files: vec![("foo.rs", TEN_MATCH_LINES)],
            args: serde_json::json!({"pattern": "match line", "max_results": 20}),
            expected_matches: 10,
            expected_total: None,
            expected_truncated: false,
            expected_file_suffix: None,
            expected_first_line: None,
            expected_first_content: None,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempdir()?;
        for (name, content) in &case.files {
            std::fs::write(dir.path().join(name), content)?;
        }
        let mut args = case.args.clone();
        args["path"] = serde_json::json!(dir.path().to_str().ok_or("temp path must be UTF-8")?);

        let result = GrepTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("grep must answer with one JSON block")?;

        let matches = result["matches"]
            .as_array()
            .ok_or("matches must be an array")?;
        assert_eq!(
            matches.len(),
            case.expected_matches,
            "case '{}': match count",
            case.name
        );
        if let Some(total) = case.expected_total {
            assert_eq!(result["total"], total, "case '{}': total", case.name);
        }
        assert_eq!(
            result["truncated"], case.expected_truncated,
            "case '{}': truncated",
            case.name
        );
        if let Some(suffix) = case.expected_file_suffix {
            let file = matches[0]["file"].as_str().ok_or("file must be a string")?;
            assert!(
                file.ends_with(suffix),
                "case '{}': expected file suffix {suffix}, got {file}",
                case.name
            );
        }
        if let Some(line) = case.expected_first_line {
            assert_eq!(matches[0]["line"], line, "case '{}': line", case.name);
        }
        if let Some(content) = case.expected_first_content {
            let actual = matches[0]["content"]
                .as_str()
                .ok_or("content must be a string")?;
            assert!(
                actual.contains(content),
                "case '{}': expected content to contain {content}, got {actual}",
                case.name
            );
        }
    }
    Ok(())
}

#[test]
fn grep_invalid_regex_returns_validation_error() -> Result<()> {
    let dir = tempdir()?;
    let args = serde_json::json!({"pattern": "[invalid", "path": dir.path().to_str().ok_or("temp path must be UTF-8")?});
    let err = GrepTool::run(&args, dir.path(), &probe())
        .err()
        .ok_or("an invalid regex must fail")?;
    assert_eq!(err.kind, ToolErrorKind::InvalidArgs);
    assert!(err.message.contains("Invalid regex pattern"));

    Ok(())
}

#[test]
fn grep_searches_subdirectories_recursively() -> Result<()> {
    let dir = tempdir()?;
    let sub = dir.path().join("subdir");
    std::fs::create_dir(&sub)?;
    std::fs::write(sub.join("nested.rs"), "deep_match\n")?;

    let args = serde_json::json!({"pattern": "deep_match", "path": dir.path().to_str().ok_or("temp path must be UTF-8")?});
    let result = GrepTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
    let result = result
        .as_json()
        .ok_or("grep must answer with one JSON block")?;

    let matches = result["matches"]
        .as_array()
        .ok_or("matches must be an array")?;
    assert_eq!(matches.len(), 1);
    let file = matches[0]["file"].as_str().ok_or("file must be a string")?;
    assert!(
        file.contains("subdir"),
        "expected subdir in path, got: {file}"
    );
    assert!(file.ends_with("nested.rs"));
    Ok(())
}

#[test]
fn grep_skips_binary_files_without_error() -> Result<()> {
    let dir = tempdir()?;
    let mut f = std::fs::File::create(dir.path().join("binary.bin"))?;
    f.write_all(&[0u8, 1u8, 2u8, 0u8])?;
    std::fs::write(dir.path().join("normal.rs"), "no match here\n")?;

    let args = serde_json::json!({"pattern": "anything", "path": dir.path().to_str().ok_or("temp path must be UTF-8")?});
    let result = GrepTool::run(&args, dir.path(), &probe());
    assert!(
        result.is_ok(),
        "should not error on binary files: {result:?}"
    );

    Ok(())
}

/// A cancel published while the search runs stops it at the next entry: the
/// answer is the not-run kind, not a partial match list.
#[tokio::test]
async fn grep_stops_on_a_cancel() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::write(dir.path().join("match.rs"), "needle\n")?;
    let bus = Bus::default();
    let stop = CancelProbe::new(bus.cancel());
    bus.cancel()
        .send(CancelEvent::Requested)
        .await
        .map_err(|error| format!("the cancel must reach the probe: {error}"))?;
    let args = serde_json::json!({
        "pattern": "needle",
        "path": dir.path().to_str().ok_or("temp path must be UTF-8")?,
    });

    // -- Exec
    let error = GrepTool::run(&args, dir.path(), &stop)
        .err()
        .ok_or("a stopped grep must answer an error")?;

    // -- Check
    assert_eq!(error.kind, ToolErrorKind::Cancelled, "kind: {error:?}");
    assert!(
        error.message.contains("grep cancelled by user"),
        "message must carry the cancel, got: {}",
        error.message
    );
    Ok(())
}

/// The face is one `{file}:{line}: {content}` per match, then the count line;
/// a truncated answer says so on the count line.
#[test]
fn grep_model_face_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        matches: Vec<(&'static str, usize, &'static str)>,
        total: usize,
        truncated: bool,
        expected: &'static str,
    }

    let cases = vec![
        Case {
            name: "one match",
            matches: vec![("foo.rs", 12, "let needle = 1;")],
            total: 1,
            truncated: false,
            expected: "foo.rs:12: let needle = 1;\n1 matches",
        },
        Case {
            name: "two matches",
            matches: vec![("foo.rs", 1, "needle a"), ("bar.rs", 7, "needle b")],
            total: 2,
            truncated: false,
            expected: "foo.rs:1: needle a\nbar.rs:7: needle b\n2 matches",
        },
        Case {
            name: "zero matches",
            matches: vec![],
            total: 0,
            truncated: false,
            expected: "0 matches",
        },
        Case {
            name: "truncated",
            matches: vec![("foo.rs", 1, "needle a")],
            total: 3,
            truncated: true,
            expected: "foo.rs:1: needle a\n3 matches, truncated",
        },
    ];

    // -- Exec & Check
    for case in cases {
        let blocks = vec![grep_payload(&case.matches, case.total, case.truncated)];
        let face = GrepTool::model_face(&blocks);
        assert_eq!(face, case.expected, "case '{}': face", case.name);
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check
/// is a parse of the whole payload, never a string search.
#[test]
fn grep_model_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("plain text")]),
        (
            "a missing truncated flag",
            vec![ToolResultContent::json(
                serde_json::json!({"matches": [], "total": 0}),
            )],
        ),
        (
            "a match without a line number",
            vec![ToolResultContent::json(serde_json::json!({
                "matches": [{"file": "a.rs", "content": "x"}],
                "total": 1,
                "truncated": false
            }))],
        ),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = GrepTool::model_face(&blocks);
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
fn grep_include_ignored_table() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    std::fs::create_dir_all(dir.path().join(".hidden"))?;
    std::fs::create_dir_all(dir.path().join(".git"))?;
    std::fs::write(dir.path().join("kept.rs"), "needle\n")?;
    std::fs::write(dir.path().join("ignored.rs"), "needle\n")?;
    std::fs::write(dir.path().join(".hidden/x.rs"), "needle\n")?;
    std::fs::write(dir.path().join(".git/o.rs"), "needle\n")?;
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
        let mut args = serde_json::json!({"pattern": "needle", "path": root});
        if let Some(flag) = include_ignored {
            args["include_ignored"] = serde_json::json!(flag);
        }
        let result = GrepTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("grep must answer with one JSON block")?;
        let mut files: Vec<&str> = result["matches"]
            .as_array()
            .ok_or("matches must be an array")?
            .iter()
            .map(|hit| hit["file"].as_str().ok_or("file must be a string"))
            .collect::<core::result::Result<_, _>>()?;
        files.sort();

        assert_eq!(files, expected, "case '{name}': files");
    }
    Ok(())
}

// The ignore-file cases live in their own file: this one has reached the
// test-file size limit.
#[path = "grep/ignore.rs"]
mod ignore;

// region:    --- Test Support

/// A probe over a fresh cancel channel nothing publishes on.
fn probe() -> CancelProbe {
    CancelProbe::new(&CancelTx::new("test", 8))
}

/// One structured grep result, shaped exactly as the handler answers.
fn grep_payload(
    matches: &[(&str, usize, &str)],
    total: usize,
    truncated: bool,
) -> ToolResultContent {
    let matches: Vec<serde_json::Value> = matches
        .iter()
        .map(|(file, line, content)| {
            serde_json::json!({"file": file, "line": line, "content": content})
        })
        .collect();
    ToolResultContent::json(serde_json::json!({
        "matches": matches,
        "total": total,
        "truncated": truncated,
    }))
}

// endregion: --- Test Support
