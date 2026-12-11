use super::*;

// ═══════════════════════════════════════════════════════════════════════════════
// Tests: line range
// ═══════════════════════════════════════════════════════════════════════════════

/// The window the read returned is the window the plan replaces: the token of
/// exactly those lines is the guard, and the plan carries both contents and the
/// line counts of each.
#[test]
fn plan_line_range_edit_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        content: &'static str,
        range: (usize, usize),
        replacement: &'static str,
        expected_content: &'static str,
        expected_previous_lines: usize,
        expected_new_lines: usize,
    }

    let cases = vec![
        Case {
            name: "replaces exactly the named lines",
            content: "a\nb\nc\nd\n",
            range: (2, 3),
            replacement: "B\nC\n",
            expected_content: "a\nB\nC\nd\n",
            expected_previous_lines: 4,
            expected_new_lines: 4,
        },
        Case {
            name: "an empty replacement deletes the lines",
            content: "a\nb\nc\nd\n",
            range: (2, 3),
            replacement: "",
            expected_content: "a\nd\n",
            expected_previous_lines: 4,
            expected_new_lines: 2,
        },
        Case {
            name: "a replacement may add more lines than it removes",
            content: "a\nb\nc\n",
            range: (2, 2),
            replacement: "x\ny\nz\n",
            expected_content: "a\nx\ny\nz\nc\n",
            expected_previous_lines: 3,
            expected_new_lines: 5,
        },
        Case {
            name: "a replacement without a terminator keeps the next line apart",
            content: "a\nb\nc\n",
            range: (2, 2),
            replacement: "x",
            expected_content: "a\nx\nc\n",
            expected_previous_lines: 3,
            expected_new_lines: 3,
        },
        Case {
            name: "the last line may be replaced without a terminator",
            content: "a\nb\n",
            range: (2, 2),
            replacement: "x",
            expected_content: "a\nx",
            expected_previous_lines: 2,
            expected_new_lines: 2,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempdir()?;
        let file = dir.path().join("sample.txt");
        fs::write(&file, case.content)?;
        let range = LineRange {
            start: case.range.0,
            end: case.range.1,
        };
        let lines = crate::tools::fs::core::split_lines_preserving_terminators(case.content);
        let window = lines[range.start - 1..range.end].concat();

        let plan = plan_line_range_edit(
            &file,
            Some(&version_token(&window)),
            range,
            case.replacement,
        )
        .map_err(|e| format!("case '{}': {e}", case.name))?;

        assert_eq!(
            plan.new_content, case.expected_content,
            "case '{}': new content",
            case.name
        );
        assert_eq!(
            plan.previous_content, case.content,
            "case '{}': previous content",
            case.name
        );
        assert_eq!(
            plan.previous_lines, case.expected_previous_lines,
            "case '{}': previous lines",
            case.name
        );
        assert_eq!(
            plan.new_lines, case.expected_new_lines,
            "case '{}': new lines",
            case.name
        );
        assert_eq!(
            plan.previous_version,
            version_token(&window),
            "case '{}': the guard token is the window's hash",
            case.name
        );
        assert!(plan.would_change, "case '{}': the edit changes", case.name);
    }
    Ok(())
}

/// A window-hash mismatch is not a silent no-op: the error carries the current
/// lines with their numbers, so the caller reconciles without reading again.
#[test]
fn plan_line_range_edit_mismatch_carries_the_numbered_lines() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.txt");
    fs::write(&file, "a\nb\nc\nd\n")?;
    let range = LineRange { start: 2, end: 3 };
    let stale = version_token("not these lines\n");

    // -- Exec
    let error = plan_line_range_edit(&file, Some(&stale), range, "x\n")
        .expect_err("a stale window token must be refused");

    // -- Check
    let (start, end, current_version, numbered_lines) = match error {
        MutateError::RangeConflict {
            start,
            end,
            current_version,
            numbered_lines,
            ..
        } => (start, end, current_version, numbered_lines),
        other => {
            return Err(format!("the mismatch must be a range conflict, got: {other}").into());
        }
    };
    assert_eq!((start, end), (2, 3), "the error names the range");
    assert_eq!(
        current_version,
        version_token("b\nc\n"),
        "the error carries the current window's token"
    );
    assert_eq!(
        numbered_lines, "2: b\n3: c\n",
        "the error carries the current lines, numbered"
    );
    assert_eq!(
        fs::read_to_string(&file)?,
        "a\nb\nc\nd\n",
        "a refused plan must not write"
    );
    Ok(())
}

/// A range that names lines the file does not have is an argument error, and its
/// message states how many lines there are.
#[test]
fn plan_line_range_edit_out_of_range_names_the_total() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.txt");
    fs::write(&file, "a\nb\nc\nd\n")?;
    let cases = [(2usize, 9usize), (4, 3), (0, 1)];

    // -- Exec & Check
    for (start, end) in cases {
        let error =
            plan_line_range_edit(&file, Some("any-version"), LineRange { start, end }, "x\n")
                .expect_err("a range outside the file must be refused");

        assert!(
            error.to_string().contains("the file has 4 lines"),
            "range {start}-{end}: the error must name the total, got: {error}"
        );
        assert!(
            matches!(error, MutateError::InvalidLineRange { .. }),
            "range {start}-{end}: the error must be the range validation, got: {error}"
        );
    }
    Ok(())
}

/// The plan is guarded twice: the window is hashed again immediately before the
/// write, so a window that changed in between is refused and nothing is written.
#[test]
fn apply_line_range_edit_refuses_a_window_changed_after_the_plan() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.txt");
    fs::write(&file, "a\nb\nc\nd\n")?;
    let range = LineRange { start: 2, end: 3 };
    let plan = plan_line_range_edit(&file, Some(&version_token("b\nc\n")), range, "x\n")
        .map_err(|e| format!("{e}"))?;
    fs::write(&file, "a\nB\nC\nd\n")?;

    // -- Exec
    let error = apply_line_range_edit(&file, range, &plan)
        .expect_err("a window changed after the plan must be refused");

    // -- Check
    assert!(
        error.to_string().contains("2: B\n3: C\n"),
        "the refusal must carry the refreshed numbered lines, got: {error}"
    );
    assert_eq!(
        fs::read_to_string(&file)?,
        "a\nB\nC\nd\n",
        "a refused write must leave the file as it stands"
    );
    Ok(())
}

/// The apply path plans, re-checks, and writes: the file holds the new window and
/// the summary states what happened.
#[test]
fn apply_line_range_edit_writes_the_new_window() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.txt");
    fs::write(&file, "a\nb\nc\nd\n")?;

    // -- Exec
    let range = LineRange { start: 2, end: 3 };
    let plan = plan_line_range_edit(&file, Some(&version_token("b\nc\n")), range, "x\ny\nz\n")
        .map_err(|e| format!("{e}"))?;
    let summary = apply_line_range_edit(&file, range, &plan).map_err(|e| format!("{e}"))?;

    // -- Check
    assert!(summary.wrote, "the apply must write");
    assert!(summary.changed, "the apply must change the file");
    assert!(!summary.noop, "the apply is not a no-op");
    assert_eq!(summary.replacements, 1, "one range is replaced");
    assert_eq!(
        summary.new_version,
        version_token("x\ny\nz\n"),
        "the new window's token is the replacement's hash"
    );
    assert_eq!(fs::read_to_string(&file)?, "a\nx\ny\nz\nd\n");
    Ok(())
}
