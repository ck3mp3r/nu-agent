//! The Lua backend's sandbox: the host-reaching faces of the standard library
//! are refused at the state build, and the pure libraries, the clock and the
//! module loader stay.

use serde_json::json;

use crate::plugin::declaration::{DeclarationError, DeclarationSource};
use crate::plugin::engine::EvalClass;

use super::support::{self, Result, declared, engine, write_script};

// region:    --- Fixtures

/// The `io` faces the state refuses.
const IO_FACES: [&str; 14] = [
    "close", "flush", "input", "lines", "open", "output", "popen", "read", "tmpfile", "type",
    "write", "stdin", "stdout", "stderr",
];

/// The base-library loaders the state refuses.
const FILE_LOADERS: [&str; 2] = ["dofile", "loadfile"];

/// The `os` calls the state refuses.
const OS_REFUSED: [&str; 7] = [
    "chdir",
    "execute",
    "getenv",
    "remove",
    "rename",
    "setlocale",
    "tmpname",
];

/// A script whose command calls the global `call` with one string argument.
fn calling_script(call: &str) -> String {
    support::script(
        "caller",
        &format!("function run()\n    return {call}(\"probe\")\nend\n"),
    )
}

// endregion: --- Fixtures

// region:    --- Tests

/// WHEN the plugin calls `io.open` while it declares itself, THEN THE declare
/// SHALL fail with the host's refusal rather than read a file.
#[test]
fn test_plugin_lua_sandbox_refuses_io_open_at_declare() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "opener",
        "local handle = io.open(\"/etc/hostname\", \"r\")\nplugin_manifest({ name = \"opener\", version = \"0.1.0\", capabilities = {}, tools = {} })\n",
    )?;
    let engine = engine(temp.path())?;

    // -- Exec
    let failure = engine
        .declare(&script)
        .err()
        .ok_or("a script that opens a file at declare must fail")?;

    // -- Check
    let DeclarationError::Script { path, message } = failure else {
        return Err(format!("the refusal must name the script, got {failure:?}").into());
    };
    assert_eq!(path, script.display().to_string());
    assert!(
        message.contains("the plugin may not call `io.open`"),
        "the declare must fail with the host's refusal, got {message}"
    );
    Ok(())
}

/// WHEN a plugin script calls any face of `io` at evaluation, THEN THE call
/// SHALL fail with the host's refusal sentence.
#[tokio::test]
async fn test_plugin_lua_sandbox_refuses_every_io_face() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;

    // -- Exec & Check
    for face in IO_FACES {
        let call = format!("io.{face}");
        let script = write_script(&temp, "caller", &calling_script(&call))?;
        let engine = declared(engine(temp.path())?, &script)?;
        let failure = engine
            .eval_command("run", json!({}), EvalClass::Tool)
            .await
            .err()
            .ok_or_else(|| format!("`{call}` must not answer"))?;
        let message = failure.to_string();
        assert!(
            message.contains(&format!("the plugin may not call `{call}`")),
            "`{call}` must fail with the host's refusal, got {message}"
        );
    }
    Ok(())
}

/// WHEN a plugin script calls a refused loader or `os` call, THEN THE call
/// SHALL fail with the host's refusal sentence.
#[tokio::test]
async fn test_plugin_lua_sandbox_refuses_the_file_loaders_and_os_calls() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let calls: Vec<String> = FILE_LOADERS
        .iter()
        .map(|name| (*name).to_string())
        .chain(OS_REFUSED.iter().map(|name| format!("os.{name}")))
        .collect();

    // -- Exec & Check
    for call in calls {
        let script = write_script(&temp, "caller", &calling_script(&call))?;
        let engine = declared(engine(temp.path())?, &script)?;
        let failure = engine
            .eval_command("run", json!({}), EvalClass::Tool)
            .await
            .err()
            .ok_or_else(|| format!("`{call}` must not answer"))?;
        let message = failure.to_string();
        assert!(
            message.contains(&format!("the plugin may not call `{call}`")),
            "`{call}` must fail with the host's refusal, got {message}"
        );
    }
    Ok(())
}

/// WHEN a plugin script calls the clock, the pure libraries or `require`, THEN
/// each SHALL answer as it does today: the refusals leave them untouched.
#[tokio::test]
async fn test_plugin_lua_sandbox_allows_the_pure_surface_and_the_clock() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let script = write_script(
        &temp,
        "allowed",
        &support::script(
            "allowed",
            r#"
local helper = require("helper")

function answers()
    return {
        helper = helper,
        time = type(os.time()),
        clock = type(os.clock()),
        date = os.date("!%Y-%m-%d", 0),
        difftime_ok = os.difftime(10, 4) == 6,
        math = math.max(2, 5),
        string = string.upper("ok"),
        table = table.concat({ "a", "b" }, ""),
        utf8 = utf8.len("hé"),
        coroutine = coroutine.wrap(function() coroutine.yield("yielded") end)(),
        require = type(require),
        package_path = type(package.path),
    }
end
"#,
        ),
    )?;
    let helper = script
        .parent()
        .ok_or("the written script must sit in a plugin directory")?
        .join("helper.lua");
    std::fs::write(&helper, "return \"helper ok\"\n")?;
    let engine = declared(engine(temp.path())?, &script)?;

    // -- Exec
    let answer = engine
        .eval_command("answers", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        answer,
        json!({
            "helper": "helper ok",
            "time": "number",
            "clock": "number",
            "date": "1970-01-01",
            "difftime_ok": true,
            "math": 5,
            "string": "OK",
            "table": "ab",
            "utf8": 2,
            "coroutine": "yielded",
            "require": "function",
            "package_path": "string",
        }),
        "the clock, the pure libraries and `require` must keep answering"
    );
    Ok(())
}

// endregion: --- Tests
