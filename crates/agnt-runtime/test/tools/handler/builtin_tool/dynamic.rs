use super::super::{BlockingTool, CancelProbe};
use super::*;
use agnt_kernel::bus::CancelTx;

/// A handler's answer reaches the model as exactly one text block: the tool's
/// `model_face`, which the default derives from the handler's own blocks.
#[tokio::test]
async fn dynamic_tool_renders_the_tool_model_face() -> TestResult<()> {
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
    assert_eq!(
        content.len(),
        1,
        "the answer is exactly one block, got: {content:?}"
    );
    assert_eq!(
        result.output().as_text(),
        Some("first block\nsecond block"),
        "the block's text is the tool's model face"
    );
    Ok(())
}

/// The seam reads the budget on every call, never once at registration: a write
/// to the handle after registration reaches the next call.
#[tokio::test]
async fn dynamic_tool_reads_the_budget_at_call_time() -> TestResult<()> {
    // -- Setup & Fixtures
    let budget = text_budget(10);
    let mut toolset = rig::tool::ToolSet::default();
    add_tool_with_budget::<TwoTextBlocksTool>(
        &mut toolset,
        "two_text_blocks",
        "Two blocks",
        budget.clone(),
    )?;

    // -- Exec: the first call truncates at the budget the handle holds now
    let mut context = rig::tool::ToolContext::new();
    let capped = toolset
        .execute(
            "two_text_blocks",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Exec: raise the handle through the writer the switch calls, call again
    budget.set_text_bytes(1_000);
    let mut context = rig::tool::ToolContext::new();
    let raised = toolset
        .execute(
            "two_text_blocks",
            &serde_json::json!({}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    let capped = capped
        .output()
        .as_text()
        .ok_or("a capped call must answer one text block")?
        .to_string();
    assert!(
        capped.contains("[output truncated:"),
        "the first call must truncate at 10 bytes, got: {capped}"
    );
    assert_eq!(
        raised.output().as_text(),
        Some("first block\nsecond block"),
        "the next call must read the raised budget"
    );
    Ok(())
}

/// A zero text budget disables text truncation at the seam.
#[tokio::test]
async fn dynamic_tool_zero_text_budget_skips_truncation() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut toolset = rig::tool::ToolSet::default();
    add_tool_with_budget::<TwoTextBlocksTool>(
        &mut toolset,
        "two_text_blocks",
        "Two blocks",
        text_budget(0),
    )?;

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
    assert_eq!(
        result.output().as_text(),
        Some("first block\nsecond block"),
        "a zero text budget must leave the output untruncated"
    );
    Ok(())
}

/// The grep handler's face is what the same structured result derives, and the
/// seam carries it as one text block: no JSON envelope and no JSON escaping.
#[tokio::test]
async fn dynamic_tool_grep_face_matches_its_structured_result() -> TestResult<()> {
    // -- Setup & Fixtures
    let cwd = std::env::temp_dir().join("nu-agent-test-builtin-face");
    std::fs::create_dir_all(&cwd)?;
    std::fs::write(cwd.join("target.txt"), "needle line\nother line\n")?;
    let args = serde_json::json!({ "pattern": "needle" });

    let mut toolset = rig::tool::ToolSet::default();
    add_blocking_tool_in::<super::super::super::grep::GrepTool>(
        &mut toolset,
        "grep",
        "Search file contents",
        &cwd,
        20_000,
    )?;

    // -- Exec
    let structured = super::super::super::grep::GrepTool::run(
        &args,
        &cwd,
        &CancelProbe::new(&CancelTx::new("test", 8)),
    )
    .map_err(|e| format!("grep must succeed: {e:?}"))?;
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute("grep", &args.to_string(), &mut context)
        .await;

    std::fs::remove_dir_all(&cwd).ok();

    // -- Check
    assert!(result.is_success(), "Expected success, got: {result:?}");
    let expected =
        <super::super::super::grep::GrepTool as BlockingTool>::model_face(structured.as_content());
    assert_eq!(
        result.output().as_text(),
        Some(expected.as_str()),
        "the seam's text must be the face its structured result derives"
    );
    assert!(
        !expected.contains("\\\""),
        "the face must carry no JSON escaping, got: {expected}"
    );
    Ok(())
}

/// The grammar maker hands the face the call's arguments as well as the content:
/// `ast`'s mode is parsed from the arguments, so a face that could not see them
/// could not tell outline from definitions.
#[tokio::test]
async fn grammar_tool_face_takes_the_call_arguments() -> TestResult<()> {
    // -- Setup & Fixtures
    let mut toolset = rig::tool::ToolSet::default();
    add_grammar_tool::<ArgumentFaceGrammarTool>(
        &mut toolset,
        "argument_face",
        "Face from the call's arguments",
        100,
    )?;

    // -- Exec
    let mut context = rig::tool::ToolContext::new();
    let result = toolset
        .execute(
            "argument_face",
            &serde_json::json!({"mode": "outline"}).to_string(),
            &mut context,
        )
        .await;

    // -- Check
    assert!(result.is_success(), "Expected success, got: {result:?}");
    let content = result.output().as_content();
    assert_eq!(
        content.len(),
        1,
        "the answer is exactly one block, got: {content:?}"
    );
    assert_eq!(
        result.output().as_text(),
        Some("outline {\"seen\":true}"),
        "the face must see the call's arguments and the handler's content"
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
    let dynamic_tool = super::super::make_blocking_tool::<super::super::super::grep::GrepTool>(
        tool_def,
        cwd.clone(),
        text_budget(20_000),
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
    let content = result.output().as_content();
    assert_eq!(
        content.len(),
        1,
        "the answer is exactly one block, got: {content:?}"
    );
    let face = result
        .output()
        .as_text()
        .ok_or("the answer must be one text block")?;

    assert!(
        face.contains("target.txt:1: needle line"),
        "the face must carry the matched line, got: {face}"
    );
    assert!(
        face.ends_with("\n1 matches"),
        "the face must end with the count line, got: {face}"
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
    let dynamic_tool = super::super::make_blocking_tool::<super::super::super::grep::GrepTool>(
        tool_def,
        cwd.clone(),
        text_budget(MAX_TOOL_OUTPUT_BYTES),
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
