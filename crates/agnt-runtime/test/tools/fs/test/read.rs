use super::*;

// ═══════════════════════════════════════════════════════════════════════════════
// Tests: read
// ═══════════════════════════════════════════════════════════════════════════════

#[test]
fn read_file_table() -> Result<()> {
    // -- Setup & Fixtures
    struct Case {
        name: &'static str,
        content: &'static str,
        offset: Option<usize>,
        limit: Option<usize>,
        expected_content: &'static str,
        expected_total_lines: usize,
    }

    let cases = vec![
        Case {
            name: "full content and metadata",
            content: "line1\nline2\nline3\n",
            offset: None,
            limit: None,
            expected_content: "line1\nline2\nline3\n",
            expected_total_lines: 3,
        },
        Case {
            name: "an offset of one names the first line",
            content: "a\nb\nc\nd\n",
            offset: Some(1),
            limit: Some(2),
            expected_content: "a\nb\n",
            expected_total_lines: 4,
        },
        Case {
            name: "empty file is deterministic",
            content: "",
            offset: None,
            limit: None,
            expected_content: "",
            expected_total_lines: 0,
        },
        Case {
            name: "offset beyond eof returns an empty window",
            content: "x\ny\n",
            offset: Some(10),
            limit: Some(3),
            expected_content: "",
            expected_total_lines: 2,
        },
        Case {
            name: "offset only windows from the offset to the end",
            content: "a\nb\nc\nd\n",
            offset: Some(3),
            limit: None,
            expected_content: "c\nd\n",
            expected_total_lines: 4,
        },
        Case {
            name: "limit only returns the first lines",
            content: "a\nb\nc\nd\n",
            offset: None,
            limit: Some(2),
            expected_content: "a\nb\n",
            expected_total_lines: 4,
        },
        Case {
            name: "offset zero acts as the first line at this layer",
            content: "only\n",
            offset: Some(0),
            limit: None,
            expected_content: "only\n",
            expected_total_lines: 1,
        },
    ];

    // -- Exec & Check
    for case in cases {
        let dir = tempdir()?;
        let file = dir.path().join("sample.txt");
        fs::write(&file, case.content)?;

        let response = read_file(
            &file,
            ReadRequest {
                offset: case.offset,
                limit: case.limit,
            },
        )
        .map_err(|e| format!("{e:?}"))?;

        assert_eq!(
            response.content, case.expected_content,
            "case '{}': content",
            case.name
        );
        assert_eq!(
            response.total_lines, case.expected_total_lines,
            "case '{}': total_lines",
            case.name
        );
        assert_eq!(response.offset, case.offset, "case '{}': offset", case.name);
        assert_eq!(response.limit, case.limit, "case '{}': limit", case.name);
        assert_eq!(
            response.version,
            version_token(case.expected_content),
            "case '{}': version must hash the returned window",
            case.name
        );
    }
    Ok(())
}

/// The token guards the window the answer carries, not the file behind it: two
/// ranges of one file carry two tokens, and a repeated read of one range carries
/// the same token. A full read carries the whole file, so its token is the
/// full-content hash.
#[test]
fn read_file_version_is_window_scoped() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempdir()?;
    let file = dir.path().join("sample.txt");
    let full_content = "line1\nline2\nline3\nline4\n";
    fs::write(&file, full_content)?;
    let request = |offset: Option<usize>, limit: Option<usize>| ReadRequest { offset, limit };

    // -- Exec
    let full = read_file(&file, request(None, None)).map_err(|e| format!("{e:?}"))?;
    let head = read_file(&file, request(Some(1), Some(2))).map_err(|e| format!("{e:?}"))?;
    let tail = read_file(&file, request(Some(3), Some(2))).map_err(|e| format!("{e:?}"))?;
    let head_again = read_file(&file, request(Some(1), Some(2))).map_err(|e| format!("{e:?}"))?;

    // -- Check
    for response in [&full, &head, &tail] {
        assert_eq!(
            response.version,
            version_token(&response.content),
            "version must hash the returned window, got content {:?}",
            response.content
        );
    }
    assert_eq!(
        full.version,
        version_token(full_content),
        "a full read must carry the full-content hash"
    );
    assert_ne!(head.version, tail.version, "different windows must differ");
    assert_eq!(
        head.version, head_again.version,
        "the same window of an unchanged file must repeat its token"
    );
    assert_ne!(
        head.version, full.version,
        "a window's token must differ from the full file's token"
    );
    Ok(())
}
