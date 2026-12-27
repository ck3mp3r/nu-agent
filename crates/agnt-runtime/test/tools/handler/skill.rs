use super::*;
use crate::types::ToolResultContent;
use agnt_kernel::bus::CancelTx;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn skill_lookup_table() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let skills_dir = dir.path().join(".agents").join("skills");
    std::fs::create_dir_all(&skills_dir)?;
    std::fs::write(skills_dir.join("test.md"), "# Test skill\ncontent here\n")?;

    let cases: Vec<(&str, &str, bool)> = vec![
        ("found skill", "test", true),
        ("missing skill", "nonexistent", false),
    ];

    // -- Exec & Check
    for (name, skill_name, expected_found) in cases {
        let args = serde_json::json!({ "name": skill_name });
        let result = SkillTool::run(&args, dir.path(), &probe()).map_err(|e| format!("{e:?}"))?;
        let result = result
            .as_json()
            .ok_or("skill must answer with one JSON block")?;

        assert_eq!(result["name"], skill_name, "case '{name}': name");
        if expected_found {
            assert!(
                result["content"]
                    .as_str()
                    .ok_or("content must be a string")?
                    .contains("content here"),
                "case '{name}': content"
            );
            assert_eq!(result["source"], "local", "case '{name}': source");
        } else {
            assert_eq!(result["found"], false, "case '{name}': found");
        }
    }
    Ok(())
}

#[test]
fn skill_missing_name_arg_returns_validation_error() -> Result<()> {
    // -- Setup & Fixtures
    let dir = tempfile::tempdir()?;
    let args = serde_json::json!({});

    // -- Exec
    let error = SkillTool::run(&args, dir.path(), &probe())
        .err()
        .ok_or("a call without a name must be rejected")?;

    // -- Check
    assert_eq!(error.kind, super::super::ToolErrorKind::InvalidArgs);
    Ok(())
}

/// A hit answers the name, source, and path header, a blank line, then the
/// skill's content; a miss answers one not-found line.
#[test]
fn skill_model_face_table() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>, &str)> = vec![
        (
            "found",
            vec![skill_found_payload(
                "test",
                "local",
                "/tmp/.agents/skills/test.md",
                "# Test skill\ncontent here\n",
            )],
            "test (local): /tmp/.agents/skills/test.md\n\n# Test skill\ncontent here\n",
        ),
        (
            "found with empty content",
            vec![skill_found_payload(
                "empty",
                "global",
                "/root/skills/empty.md",
                "",
            )],
            "empty (global): /root/skills/empty.md\n\n",
        ),
        (
            "not found",
            vec![skill_not_found_payload("nonexistent")],
            "skill not found: nonexistent",
        ),
    ];

    // -- Exec & Check
    for (name, blocks, expected) in cases {
        let face = SkillTool::model_face(&blocks);
        assert_eq!(face, expected, "case '{name}': face");
    }
    Ok(())
}

/// A shape the handler never produces falls back to the block face: the check
/// is a parse of the whole payload, never a string search.
#[test]
fn skill_model_face_falls_back_for_a_foreign_shape() -> Result<()> {
    // -- Setup & Fixtures
    let cases: Vec<(&str, Vec<ToolResultContent>)> = vec![
        ("plain text", vec![ToolResultContent::text("plain text")]),
        (
            "found true is never produced",
            vec![ToolResultContent::json(serde_json::json!({
                "name": "test",
                "found": true
            }))],
        ),
        (
            "a name alone carries no shape",
            vec![ToolResultContent::json(serde_json::json!({"name": "test"}))],
        ),
        (
            "a hit without a path",
            vec![ToolResultContent::json(serde_json::json!({
                "name": "test",
                "source": "local",
                "content": "body"
            }))],
        ),
    ];

    // -- Exec & Check
    for (name, blocks) in cases {
        let face = SkillTool::model_face(&blocks);
        assert_eq!(
            face,
            crate::tools::limits::blocks_face(&blocks).unwrap_or_default(),
            "case '{name}': an unknown shape must fall back to the block face"
        );
    }
    Ok(())
}

// region:    --- Test Support

/// A probe over a fresh cancel channel nothing publishes on.
fn probe() -> CancelProbe {
    CancelProbe::new(&CancelTx::new("test", 8))
}

/// One structured hit, shaped exactly as the handler answers.
fn skill_found_payload(name: &str, source: &str, path: &str, content: &str) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "name": name,
        "source": source,
        "path": path,
        "content": content,
    }))
}

/// One structured miss, shaped exactly as the handler answers.
fn skill_not_found_payload(name: &str) -> ToolResultContent {
    ToolResultContent::json(serde_json::json!({
        "name": name,
        "found": false,
    }))
}

// endregion: --- Test Support
