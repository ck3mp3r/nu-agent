//! The Lua backend's eval faces: a declared command runs with the model's JSON
//! arguments, its answer becomes JSON again, and the tool's `preview` renders the
//! pre-gate card.

use std::path::Path;
use std::time::Duration;

use agnt_kernel::{ErrorRecord, ToolErrorKind};
use serde_json::json;

use crate::plugin::declaration::{DeclarationError, DeclarationSource, PluginDeclaration};
use crate::plugin::engine::{EngineError, EvalClass};
use crate::plugin::lua::LuaEngine;
use crate::plugin::preview::PluginPreviews;
use crate::tools::closure::ClosureEvaluator;

use super::support::{self, Result, declared, engine, write_script};

// region:    --- Fixtures

/// The greeter fixture: the Lua twin of the Nushell greeter, declaring the two
/// tools `greet` and `add`.
fn greeter_script() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("test/plugin/fixtures/plugins/tools/greeter/init.lua")
}

/// A script whose two commands answer a table and nil.
const ANSWER_SCRIPT: &str = r#"
function record()
    return { result = "ok", count = 2 }
end

function nothing()
    return nil
end
"#;

/// A script whose command raises a Lua error.
const FAILING_SCRIPT: &str = r#"
function erupt()
    error("the diagram has no nodes")
end
"#;

/// A script whose command calls `os.exit`: the host's process must outlive it.
const EXITING_SCRIPT: &str = r#"
function bye()
    os.exit(0)
end
"#;

/// A script that calls `os.exit` while it declares itself.
const EXITING_LOAD_SCRIPT: &str = "os.exit(0)\n";

/// A script whose two parameters are named in no alphabetical order.
const ORDER_SCRIPT: &str = r#"
function pair(zeta, alpha)
    return zeta .. "-" .. alpha
end
"#;

/// A script declaring one tool and the preview command that renders its card.
const PREVIEW_SCRIPT: &str = r#"
plugin_manifest({
    name = "previewer",
    version = "0.1.0",
    capabilities = {},
    tools = {
        {
            name = "prose",
            description = "Write about a topic.",
            preview = "prose_preview",
            parameters = {
                type = "object",
                properties = { topic = { type = "string" } },
                required = { "topic" },
            },
        },
    },
})

function prose(topic)
    return "wrote about " .. topic
end

function prose_preview(topic)
    return "Would write about " .. topic .. "."
end
"#;

/// An engine over `cwd` that has declared the greeter fixture.
fn greeter_engine(cwd: &Path) -> Result<LuaEngine> {
    declared(engine(cwd)?, &greeter_script())
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the model calls a Lua-declared tool, THEN THE function SHALL run with the
/// JSON arguments bound to its parameters, and its answer SHALL arrive as JSON
/// text or number.
#[tokio::test]
async fn test_plugin_lua_eval_command_binds_the_arguments_to_the_parameters() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = greeter_engine(temp.path())?;

    // -- Exec
    let greeting = engine
        .eval_command("greet", json!({ "name": "Ada" }), EvalClass::Tool)
        .await?;
    let sum = engine
        .eval_command("add", json!({ "x": 2, "y": 3 }), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        greeting,
        json!("hello, Ada!"),
        "a string answer must arrive as JSON text"
    );
    assert_eq!(
        sum,
        json!(5),
        "a number answer must arrive as a JSON number"
    );
    Ok(())
}

/// WHEN a declared command answers a table or nothing, THEN THE answer SHALL
/// arrive as a JSON value or null: a Lua table is the record, nil is nothing.
#[tokio::test]
async fn test_plugin_lua_eval_command_answers_a_table_and_nil_as_json() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "answerer",
        &support::script("answerer", ANSWER_SCRIPT),
    )?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let record = engine
        .eval_command("record", json!({}), EvalClass::Tool)
        .await?;
    let nothing = engine
        .eval_command("nothing", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        record,
        json!({ "result": "ok", "count": 2 }),
        "a table answer must arrive as the JSON value it holds"
    );
    assert_eq!(
        nothing,
        json!(null),
        "a nil answer must arrive as JSON null"
    );
    Ok(())
}

/// WHEN a command the script does not define is called, THEN THE call SHALL
/// answer that no such command is defined.
#[tokio::test]
async fn test_plugin_lua_eval_command_answers_no_such_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = greeter_engine(temp.path())?;

    // -- Exec
    let failure = engine
        .eval_command("nope", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("the script defines no `nope`")?;

    // -- Check
    assert!(
        matches!(&failure, EngineError::MissingCommand(name) if name == "nope"),
        "the failure must name the command, got {failure:?}"
    );
    Ok(())
}

/// WHEN an engine declared no script, THEN THE call SHALL answer that the command
/// is undefined rather than evaluating anything.
#[tokio::test]
async fn test_plugin_lua_eval_command_without_a_declared_script_answers_missing() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = engine(temp.path())?;

    // -- Exec
    let failure = engine
        .eval_command("greet", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("an engine with no script defines no command")?;

    // -- Check
    assert!(
        matches!(&failure, EngineError::MissingCommand(name) if name == "greet"),
        "the failure must name the command, got {failure:?}"
    );
    Ok(())
}

/// WHEN the arguments are not a JSON object, THEN THE call SHALL answer an
/// arguments failure naming the command.
#[tokio::test]
async fn test_plugin_lua_eval_command_refuses_arguments_that_are_not_an_object() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = greeter_engine(temp.path())?;

    // -- Exec
    let failure = engine
        .eval_command("greet", json!("Ada"), EvalClass::Tool)
        .await
        .err()
        .ok_or("a bare string cannot bind to a command's parameters")?;

    // -- Check
    assert!(
        matches!(&failure, EngineError::Arguments { command, .. } if command == "greet"),
        "the failure must be the arguments failure, got {failure:?}"
    );
    Ok(())
}

/// WHEN a Lua function raises a runtime error, THEN THE failure SHALL carry the
/// Lua error's own text through the engine error's record chain.
#[tokio::test]
async fn test_plugin_lua_eval_command_surfaces_a_lua_error() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "failing",
        &support::script("failing", FAILING_SCRIPT),
    )?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let failure = engine
        .eval_command("erupt", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("a function that raises must not answer")?;

    // -- Check
    let record = ErrorRecord::from(&failure);
    assert_eq!(
        record.kind,
        ToolErrorKind::Other,
        "a script's own failure must classify as the engine's own, got {record:?}"
    );
    assert!(
        record.message.contains("the diagram has no nodes"),
        "the record must carry the Lua error's own text, got {}",
        record.message
    );
    Ok(())
}

/// WHEN arguments arrive in whatever order the argument object kept, THEN THE
/// function SHALL receive them in alphabetical order of their names.
///
/// The two orders differ here: the function declares `zeta` first and the
/// argument object holds `zeta` first, so a binding that followed the object's
/// own order would answer `A-B`.
#[tokio::test]
async fn test_plugin_lua_eval_command_binds_the_arguments_in_alphabetical_order() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "ordered", &support::script("ordered", ORDER_SCRIPT))?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "pair",
            json!({ "zeta": "A", "alpha": "B" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        answer,
        json!("B-A"),
        "`alpha` must bind first and `zeta` second: the binding sorts the argument names"
    );
    Ok(())
}

/// WHEN a Lua plugin calls `os.exit`, THEN THE call SHALL fail with the host's
/// refusal rather than ending the agent's process.
#[tokio::test]
async fn test_plugin_lua_eval_refuses_os_exit() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "exiter", &support::script("exiter", EXITING_SCRIPT))?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let failure = engine
        .eval_command("bye", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("`os.exit` must not answer: it may not end the host")?;

    // -- Check
    let EngineError::Lua(message) = &failure else {
        return Err(format!("`os.exit` must raise a Lua failure: {failure:?}").into());
    };
    assert!(
        message.contains("may not exit the host"),
        "the failure must state the host's refusal, got {message}"
    );
    Ok(())
}

/// WHEN a Lua plugin calls `os.exit` while it declares itself, THEN THE load
/// SHALL fail with the host's refusal: the state carries no way to end the
/// agent, at declaration as at any evaluation.
#[tokio::test]
async fn test_plugin_lua_declare_refuses_os_exit() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "exiter", EXITING_LOAD_SCRIPT)?;
    let engine = engine(temp.path())?;

    // -- Exec
    let failure = engine
        .declare(&script)
        .err()
        .ok_or("a script that calls `os.exit` must not declare")?;

    // -- Check
    let DeclarationError::Script { path, message } = failure else {
        return Err(format!("the refusal must name the script, got {failure:?}").into());
    };
    assert_eq!(path, script.display().to_string());
    assert!(
        message.contains("may not exit the host"),
        "the failure must state the host's refusal, got {message}"
    );
    Ok(())
}

/// WHEN a tool declares `preview`, THEN THE preview function SHALL receive the
/// arguments and its text SHALL reach the ask context unchanged.
#[tokio::test]
async fn test_plugin_lua_preview_answer_reaches_the_ask_context() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(&temp, "previewer", PREVIEW_SCRIPT)?;
    let engine = declared(engine(temp.path())?, &script)?;
    let declaration = PluginDeclaration::load(&engine, &script)?;
    let previews = PluginPreviews::default().append_tools(
        &declaration.manifest().tools,
        &engine,
        Duration::from_secs(5),
    );

    // -- Exec
    let card = previews
        .ask_context("prose", &json!({ "topic": "tea" }))
        .await;

    // -- Check
    let card = card.ok_or("the declared preview must answer a card")?;
    assert_eq!(
        card.preview.as_deref(),
        Some("Would write about tea."),
        "the preview function's text must reach the ask context"
    );
    Ok(())
}

/// WHEN a script tool is called on the closure seam, THEN THE seam SHALL answer
/// the unavailable failure: a plugin tool rides the declared-command seam.
#[test]
fn test_plugin_lua_eval_tool_answers_the_unavailable_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = engine(temp.path())?;

    // -- Exec
    let failure = engine
        .eval_tool("greet", &json!({}))
        .err()
        .ok_or("the closure seam evaluates no script tool")?;

    // -- Check
    assert!(
        matches!(&failure, crate::error::RuntimeError::Custom(message) if message == "script tools are not available for this engine"),
        "the failure must state that script tools are unavailable, got {failure:?}"
    );
    Ok(())
}

// endregion: --- Tests
