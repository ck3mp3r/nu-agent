use super::*;

// ═══════════════════════════════════════════════════════════════════════════════
// Tests: search_replace miss hints
// ═══════════════════════════════════════════════════════════════════════════════

/// A miss the model can act on: the replacement it already wrote is named by
/// line, otherwise a literal miss carries up to three numbered candidate lines in
/// the read face's gutter, and a miss with nothing to point at keeps the plain
/// sentence.
#[tokio::test]
async fn edit_search_miss_hints_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        seed: &'static str,
        search: &'static str,
        replacement: &'static str,
        match_mode: Option<&'static str>,
        expected_message: &'static str,
        exact: bool,
    }

    let cases = vec![
        Case {
            name: "the replacement is already present",
            seed: "one\ntwo\nthree\n",
            search: "two-ish",
            replacement: "three",
            match_mode: None,
            expected_message: "edit no change: the replacement is already present at line 3 — the edit is already applied",
            exact: true,
        },
        Case {
            name: "the three closest lines, ties by earlier line",
            seed: "zzz\n\nalphx one\nalphx two\nalphx three\nalphx four\n",
            search: "alpha",
            replacement: "omega",
            match_mode: None,
            expected_message: "search string not found; closest lines: 3: alphx one | 4: alphx two | 5: alphx three",
            exact: true,
        },
        Case {
            name: "nothing to point at keeps the plain sentence",
            seed: "\n\n",
            search: "alpha",
            replacement: "omega",
            match_mode: None,
            expected_message: "edit no change: search string not found in",
            exact: false,
        },
        Case {
            name: "a regex miss keeps the plain sentence",
            seed: "alpha one\nalpha two\n",
            search: "alpha\\s+\\d",
            replacement: "omega",
            match_mode: Some("regex"),
            expected_message: "edit no change: search string not found in",
            exact: false,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("target.txt");
        std::fs::write(&path, case.seed)?;
        let mut operation = serde_json::json!({
            "type": "search_replace",
            "search": case.search,
            "replacement": case.replacement,
        });
        if let Some(match_mode) = case.match_mode {
            operation["match_mode"] = serde_json::json!(match_mode);
        }
        let args = serde_json::json!({
            "path": path.to_str().ok_or("temp path must be UTF-8")?,
            "operation": operation,
        });

        let error = EditTool::execute(&args, dir.path(), &CancelTx::new("test", 8))
            .await
            .err()
            .ok_or_else(|| format!("case '{}': the miss must fail the tool call", case.name))?;

        if case.exact {
            assert_eq!(
                error.message, case.expected_message,
                "case '{}': message",
                case.name
            );
        } else {
            assert!(
                error.message.contains(case.expected_message),
                "case '{}': message must contain {:?}, got: {}",
                case.name,
                case.expected_message,
                error.message
            );
        }
        assert_eq!(
            error.kind,
            crate::tools::handler::ToolErrorKind::InvalidArgs,
            "case '{}': kind",
            case.name
        );
        assert_eq!(
            std::fs::read_to_string(&path)?,
            case.seed,
            "case '{}': a miss must leave the file untouched",
            case.name
        );
    }
    Ok(())
}

/// A file that changes after the plan but before the write refuses it: the search
/// is re-run on the file as it is now, and the miss is answered with its hints.
#[tokio::test]
async fn edit_search_miss_after_a_pre_write_change() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("target.txt");
    std::fs::write(&path, "alpha beta\n")?;
    let args = serde_json::json!({
        "path": path.to_str().ok_or("temp path must be UTF-8")?,
        "operation": {
            "type": "search_replace",
            "search": "alpha",
            "replacement": "omega",
        },
    });

    // -- Exec: the plan matches; the file then changes so the search no longer does
    let operation = crate::tools::fs::core::EditOperation {
        search: "alpha".to_string(),
        replacement: "omega".to_string(),
        match_mode: crate::tools::fs::core::EditMatchMode::Literal,
        occurrence: crate::tools::fs::core::EditOccurrence::First,
    };
    let plan = crate::tools::fs::core::plan_search_replace_edit(&path, &operation)?;
    assert!(plan.would_change, "the plan must match the seeded line");
    std::fs::write(&path, "gamma delta\n")?;

    let summary = crate::tools::fs::core::apply_search_replace_edit(&path, &operation)?;

    // -- Check
    assert!(!summary.wrote, "a broken match must not write");
    assert!(!summary.changed, "a broken match changes nothing");
    assert!(summary.noop, "a broken match is a no-op, not an error");
    assert_eq!(summary.replacements, 0);
    assert_eq!(
        std::fs::read_to_string(&path)?,
        "gamma delta\n",
        "the file as it stands must be kept"
    );

    // The handler, handed the same call, answers the miss with its hints.
    let error = EditTool::execute(&args, dir.path(), &CancelTx::new("test", 8))
        .await
        .err()
        .ok_or("the changed file must make the edit miss")?;
    assert!(
        error.message.contains("search string not found"),
        "the miss must carry its hint, got: {}",
        error.message
    );
    Ok(())
}
