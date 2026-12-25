//! The mermaid twin's declared tool and the preview it names: the source is the
//! whole argument, a drawable block answers the fixed record, a block the
//! dispatcher cannot name fails with the three-line message, and the preview
//! draws the card the host shows before the gate.

use std::time::Duration;

use serde_json::json;

use crate::plugin::declaration::PluginDeclaration;
use crate::plugin::engine::EvalClass;
use crate::plugin::lua::LuaEngine;
use crate::plugin::preview::PluginPreviews;

use super::super::support::Result;
use super::fixtures::{assert_rejection, lua_script, mermaid_engine, refusal};

// region:    --- Tests

/// WHEN the model calls the declared tool with a block the plugin can draw, THEN
/// THE call SHALL answer the fixed record and write nothing.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_answers_the_render_record() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "graph LR; A --> B" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        answer,
        json!({ "result": "rendered" }),
        "the tool answers the record and nothing else"
    );
    Ok(())
}

/// WHEN the model calls the declared tool with a source whose first statement
/// names no family, THEN THE call SHALL fail with the three-line message: the
/// block's first statement, the offending statement with its physical line, and
/// the reason.
///
/// The message the tool raises carries no Lua location prefix: it is raised at
/// level zero, so the script's own words survive whole. What the model reads is
/// that message inside the engine's own sentence, under the Lua runtime's
/// `runtime error:` lead-in and ahead of the runtime's stack traceback.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_rejects_an_unknown_family() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let message = refusal(&engine, "gantt A plan").await?;

    // -- Check
    assert_rejection(
        &message,
        "cannot render: gantt A plan\n  line 1: gantt A plan\n  why: unknown family",
    );
    Ok(())
}

/// WHEN the model calls the declared tool with no statement at all, THEN THE
/// call SHALL fail with the three-line message under no header.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_rejects_an_empty_source() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let message = refusal(&engine, "").await?;

    // -- Check
    assert_rejection(&message, "cannot render: \n  line 1\n  why: empty source");
    Ok(())
}

/// WHEN blank lines or a frontmatter block shift the header down the source, THEN
/// THE rejection SHALL name the physical line the header sits on, not the top of
/// the block it was read from.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_reports_the_shifted_header_line() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, line) in [
        ("\ngantt A plan", 2),
        ("---\ntitle: x\n---\ngantt A plan", 4),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(
            &message,
            &format!(
                "cannot render: gantt A plan\n  line {line}: gantt A plan\n  why: unknown family"
            ),
        );
    }
    let unshifted = refusal(&engine, "gantt A plan").await?;
    assert_rejection(
        &unshifted,
        "cannot render: gantt A plan\n  line 1: gantt A plan\n  why: unknown family",
    );
    Ok(())
}

/// WHEN the source opens with a YAML frontmatter block, THEN THE block SHALL be
/// accepted and skipped: the family reads from the statement after the closing
/// line.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_accepts_a_leading_frontmatter_block() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": "---\ntitle: x\n---\nflowchart TB\n A --> B" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        answer,
        json!({ "result": "rendered" }),
        "the frontmatter block is dropped and the flowchart header is read"
    );
    Ok(())
}

/// WHEN the opening `---` line has no closing `---`, THEN THE line SHALL read as
/// an ordinary statement, so the block rejects on it at line 1.
#[tokio::test]
async fn test_plugin_lua_mermaid_tool_reads_an_unclosed_open_line_as_a_statement() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec
    let message = refusal(&engine, "---\ntitle: x\nflowchart TB\n A --> B").await?;

    // -- Check
    assert_rejection(
        &message,
        "cannot render: ---\n  line 1: ---\n  why: unknown family",
    );
    Ok(())
}

/// WHEN the host asks the declared preview for a source the dispatcher cannot
/// name, THEN THE ask context SHALL carry the verbatim fallback card.
#[tokio::test]
async fn test_plugin_lua_mermaid_preview_answers_the_fallback_card() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 0)?;
    let previews = previews(&engine)?;

    // -- Exec
    let card = previews
        .ask_context(
            "render_mermaid",
            &json!({ "content": "gantt\n  title A plan" }),
        )
        .await;

    // -- Check
    let card = card.ok_or("the declared preview must answer a card")?;
    assert_eq!(
        card.preview.as_deref(),
        Some("mermaid: unrendered — source follows\ngantt\n  title A plan"),
        "the card says the source was not rendered, then prints it as it arrived"
    );
    Ok(())
}

/// WHEN the host asks the preview for a block its own family rejects, THEN THE
/// card SHALL be the verbatim fallback: the source still reaches the reader, and
/// the tool call is where the three-line rejection is read.
#[tokio::test]
async fn test_plugin_lua_mermaid_preview_falls_back_for_a_rejected_block() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 40)?;
    let previews = previews(&engine)?;

    // -- Exec
    let card = previews
        .ask_context(
            "render_mermaid",
            &json!({ "content": "mindmap\n root\n  one\n      deep" }),
        )
        .await;

    // -- Check
    let card = card.ok_or("the declared preview must answer a card")?;
    assert_eq!(
        card.preview.as_deref(),
        Some("mermaid: unrendered — source follows\nmindmap\n root\n  one\n      deep"),
        "a block its family rejects draws the source it was given"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The pre-gate card producers of the engine that declared the mermaid script.
fn previews(engine: &LuaEngine) -> Result<PluginPreviews> {
    let script = lua_script();
    let declaration = PluginDeclaration::load(engine, &script)?;
    Ok(PluginPreviews::default().append_tools(
        &declaration.manifest().tools,
        engine,
        Duration::from_secs(5),
    ))
}

// endregion: --- Test Support
