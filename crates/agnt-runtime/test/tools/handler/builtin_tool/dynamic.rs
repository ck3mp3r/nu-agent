use super::*;
use agnt_kernel::bus::CancelTx;

/// A handler's blocks reach the tool server untouched while the model-visible
/// face fits the byte budget.
#[tokio::test]
async fn dynamic_tool_passes_blocks_through_when_they_fit() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut toolset = rig::tool::ToolSet::default();
    add_tool::<TwoTextBlocksTool>(&mut toolset, "two_text_blocks", "Two blocks", 100)?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "two_text_blocks",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    assert!(result.is_success(), "Expected success, got: {result:?}");
    let content = result.output().as_content();
    let texts: Vec<&str> = content
        .iter()
        .map(|block| match block {
            crate::types::ToolResultContent::Text(text) => Ok(text.text.as_str()),
            other => Err(format!("a text block was expected, got: {other:?}")),
        })
        .collect::<core::result::Result<_, _>>()?;
    assert_eq!(
        texts,
        vec!["first block", "second block"],
        "both blocks must reach the server in order"
    );
    Ok(())
}

/// An over-budget handler output collapses to one text block: the joined face
/// truncated, with the spill recovery note.
#[tokio::test]
async fn dynamic_tool_collapses_blocks_on_overflow() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut toolset = rig::tool::ToolSet::default();
    add_tool::<TwoTextBlocksTool>(&mut toolset, "two_text_blocks", "Two blocks", 10)?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "two_text_blocks",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    assert!(result.is_success(), "Expected success, got: {result:?}");
    let text = result
        .output()
        .as_text()
        .ok_or("an overflow must collapse to one text block")?;
    assert!(
        text.starts_with("first bloc"),
        "the block must hold the first bytes of the joined face, got: {text}"
    );
    assert!(
        text.contains("[output truncated:"),
        "the block must carry the spill recovery note, got: {text}"
    );
    Ok(())
}

#[tokio::test]
async fn dynamic_tool_calls_grep_tool() -> TestResult<()> {
    let tool_def = ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new("grep")?,
        description: "Search file contents".to_string(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string" }
            },
            "required": ["pattern"]
        }),
    };

    let temp_dir = std::env::temp_dir();
    let cwd = temp_dir.join("nu-agent-test-builtin-adapter");
    std::fs::create_dir_all(&cwd)?;

    let bus = CancelTx::new("test", 8);
    let dynamic_tool = super::super::make_dynamic_tool::<super::super::super::grep::GrepTool>(
        tool_def,
        cwd.clone(),
        20_000,
        &bus,
    );

    let target_file = cwd.join("target.txt");
    std::fs::write(&target_file, "needle line\nother line\n")?;

    let mut toolset = rig::tool::ToolSet::default();
    toolset.add_dynamic_tool(dynamic_tool);

    let args = serde_json::json!({ "pattern": "needle" });
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute("grep", &args.to_string(), &mut context)
        .await;

    std::fs::remove_dir_all(&cwd).ok();

    assert!(result.is_success(), "Expected success, got: {:?}", result);
    let result_str = result.output().render();
    let result_json: serde_json::Value = serde_json::from_str(&result_str)?;

    assert_eq!(result_json["total"], 1);
    assert!(
        result_json["matches"][0]["content"]
            .as_str()
            .ok_or("match content should be a string")?
            .contains("needle")
    );
    Ok(())
}

#[tokio::test]
async fn dynamic_tool_truncates_large_output() -> TestResult<()> {
    use crate::tools::limits::MAX_TOOL_OUTPUT_BYTES;

    let temp_dir = std::env::temp_dir();
    let cwd = temp_dir.join("nu-agent-test-builtin-adapter-truncate");
    std::fs::create_dir_all(&cwd)?;

    // Create a file with many long matching lines so grep output exceeds the limit.
    let long_line = format!("needle {}\n", "x".repeat(300));
    let big_content = long_line.repeat(MAX_TOOL_OUTPUT_BYTES + 1_000);
    let target_file = cwd.join("big.txt");
    std::fs::write(&target_file, &big_content)?;

    let tool_def = ToolDefinition {
        annotations: crate::types::ToolAnnotations::default(),
        name: ToolName::new("grep")?,
        description: "Search file contents".to_string(),
        parameters: serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string" }
            },
            "required": ["pattern"]
        }),
    };
    let bus = CancelTx::new("test", 8);
    let dynamic_tool = super::super::make_dynamic_tool::<super::super::super::grep::GrepTool>(
        tool_def,
        cwd.clone(),
        MAX_TOOL_OUTPUT_BYTES,
        &bus,
    );

    let mut toolset = rig::tool::ToolSet::default();
    toolset.add_dynamic_tool(dynamic_tool);

    let args = serde_json::json!({ "pattern": "needle" });
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute("grep", &args.to_string(), &mut context)
        .await;

    std::fs::remove_dir_all(&cwd).ok();

    assert!(result.is_success(), "Expected success, got: {:?}", result);
    let result_str = result.output().render();

    assert!(
        result_str.contains("[output truncated:"),
        "large builtin output must be truncated; got {} bytes, no marker",
        result_str.len()
    );
    Ok(())
}
