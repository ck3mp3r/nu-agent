//! The mermaid fixture's preview seam: the declared tool names the command the
//! host calls before the gate, that command renders the declared `content`, and
//! neither it nor the tool's own run touches the filesystem.
//!
//! The script is evaluated as a plugin session sees it — the whole `mod.nu` in
//! one engine, then the declared commands called through the tool seam — so what
//! is asserted is what a host would run.

use std::path::{Path, PathBuf};

use nu_protocol::Signals;

use crate::plugin::HostServices;
use crate::plugin::declaration::PluginDeclaration;
use crate::plugin::engine::{EmbeddedEngine, EvalClass};

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Tests

/// WHEN the mermaid fixture loads, THE plugin declaration SHALL carry one tool
/// whose `preview` names the command the script defines for it.
#[test]
fn test_plugin_engine_preview_fixture_declares_its_preview_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = EmbeddedEngine::new(temp.path(), Signals::empty(), HostServices::default())?;

    // -- Exec
    let declaration = PluginDeclaration::load(&engine, &script())?;

    // -- Check
    let tools = &declaration.manifest().tools;
    let [tool] = tools.as_slice() else {
        return Err(format!("the mermaid fixture must declare one tool: {tools:?}").into());
    };
    assert_eq!(
        tool.name, "write_diagram",
        "the fixture must declare the tool the preview belongs to"
    );
    assert_eq!(
        tool.preview.as_deref(),
        Some("write_diagram_preview"),
        "the declared tool must name the command the host calls before the gate"
    );
    Ok(())
}

/// WHEN `write_diagram_preview` runs on mermaid `content`, THE return SHALL be
/// terminal output carrying the nodes and the edges of that content.
#[tokio::test]
async fn test_plugin_engine_preview_renders_the_declared_content() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = fixture_engine(temp.path()).await?;

    // -- Exec
    let preview = engine
        .eval_tool(
            "write_diagram_preview",
            arguments("graph TD; a-->b; b-->c", "diagram.md"),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let rendered = preview.as_str().ok_or("the preview must answer text")?;
    assert!(
        rendered.contains("nodes: a, b, c"),
        "the preview must list the nodes of the content; got {rendered:?}"
    );
    assert!(
        rendered.contains("a --> b") && rendered.contains("b --> c"),
        "the preview must list the edges of the content; got {rendered:?}"
    );
    Ok(())
}

/// WHEN two different `content` values render, THE two previews SHALL differ, and
/// each SHALL carry the edges of its own content: the card reflects the input, it
/// is never a canned string.
#[tokio::test]
async fn test_plugin_engine_preview_differs_for_different_content() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = fixture_engine(temp.path()).await?;

    // -- Exec
    let first = engine
        .eval_tool(
            "write_diagram_preview",
            arguments("graph TD; a-->b", "diagram.md"),
            EvalClass::Tool,
        )
        .await?;
    let second = engine
        .eval_tool(
            "write_diagram_preview",
            arguments("graph LR; x-->y", "diagram.md"),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let first = first.as_str().ok_or("the first preview must answer text")?;
    let second = second
        .as_str()
        .ok_or("the second preview must answer text")?;
    assert_ne!(
        first, second,
        "two different contents must render two different previews"
    );
    assert!(
        first.contains("a --> b") && !first.contains("x --> y"),
        "the first preview must carry its own content only; got {first:?}"
    );
    assert!(
        second.contains("x --> y") && !second.contains("a --> b"),
        "the second preview must carry its own content only; got {second:?}"
    );
    Ok(())
}

/// WHEN `write_diagram` runs, THE command SHALL answer a record whose `result`
/// names the path and whose `display` renders the content, and SHALL create no
/// file: the fixture fakes the write.
#[tokio::test]
async fn test_plugin_engine_diagram_run_answers_result_and_display() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = fixture_engine(temp.path()).await?;
    let target = temp.path().join("diagram.md");
    let expected = format!("wrote {}", target.display());

    // -- Exec
    let answer = engine
        .eval_tool(
            "write_diagram",
            arguments("graph TD; a-->b", &target),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    let record = answer.as_object().ok_or("the tool must answer a record")?;
    assert_eq!(
        record.get("result").and_then(|value| value.as_str()),
        Some(expected.as_str()),
        "the result must say what the write would have written"
    );
    assert!(
        record
            .get("display")
            .and_then(|value| value.as_str())
            .is_some_and(|display| display.contains("a --> b")),
        "the display must render the content; got {record:?}"
    );
    assert!(
        !target.exists(),
        "the fixture fakes the write: it must create no file"
    );
    assert!(
        entries(temp.path())?.is_empty(),
        "the tool must leave the session directory empty"
    );
    Ok(())
}

/// WHEN either diagram command runs, THE command SHALL leave the session directory
/// and the fixture directory unchanged: neither the preview nor the run writes.
#[tokio::test]
async fn test_plugin_engine_diagram_commands_write_no_file() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = fixture_engine(temp.path()).await?;
    let fixture_before = entries(&fixture())?;

    // -- Exec
    engine
        .eval_tool(
            "write_diagram_preview",
            arguments("graph TD; a-->b", "diagram.md"),
            EvalClass::Tool,
        )
        .await?;
    engine
        .eval_tool(
            "write_diagram",
            arguments("graph TD; a-->b", "diagram.md"),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert!(
        entries(temp.path())?.is_empty(),
        "neither command may write beside the session"
    );
    assert_eq!(
        entries(&fixture())?,
        fixture_before,
        "neither command may touch the plugin's own directory"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The mermaid fixture's plugin directory.
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("test/plugin/fixtures/plugins/mermaid/mermaid")
}

/// The mermaid fixture's script.
fn script() -> PathBuf {
    fixture().join("mod.nu")
}

/// An engine over `workdir` that has evaluated the mermaid fixture's script, so
/// every command it declares is callable.
async fn fixture_engine(workdir: &Path) -> Result<EmbeddedEngine> {
    let engine = EmbeddedEngine::new(workdir, Signals::empty(), HostServices::default())?;
    let source = std::fs::read_to_string(script())?;
    engine.eval_script(&source).await?;
    Ok(engine)
}

/// The arguments a model passes to either diagram command.
fn arguments(content: &str, path: impl AsRef<Path>) -> serde_json::Value {
    serde_json::json!({
        "content": content,
        "path": path.as_ref().display().to_string(),
    })
}

/// The entry names of `dir`, sorted: a snapshot a write would change.
fn entries(dir: &Path) -> Result<Vec<String>> {
    let mut names: Vec<String> = std::fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<core::result::Result<Vec<String>, std::io::Error>>()?;
    names.sort();
    Ok(names)
}

// endregion: --- Test Support
