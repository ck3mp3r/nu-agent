use super::*;
use agnt_kernel::bus::CancelTx;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
async fn skill_lookup_table() -> Result<()> {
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
        let result = SkillTool::execute(&args, dir.path(), &CancelTx::new("test", 8))
            .await
            .map_err(|e| format!("{e:?}"))?;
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

#[tokio::test]
async fn skill_missing_name_arg_returns_validation_error() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let args = serde_json::json!({});
    let result = SkillTool::execute(&args, dir.path(), &CancelTx::new("test", 8)).await;
    assert!(result.is_err());
    assert_eq!(
        result.unwrap_err().kind,
        super::super::ToolErrorKind::InvalidArgs
    );
    Ok(())
}
