//! Shared fixtures for the mermaid twin's tests: the two plugin scripts, the
//! manifest the sibling `mod.nu` declares, and an engine whose display context
//! publishes a width.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use agnt_kernel::{ErrorRecord, ToolErrorKind};

use crate::config::PluginConfig;
use crate::plugin::engine::EvalClass;
use crate::plugin::lua::LuaEngine;
use crate::plugin::{DisplayContext, HostServices};

use super::super::support::{Result, declared};

// region:    --- Fixtures

/// The shipped plugin directory, from the workspace root this crate sits two
/// levels below.
pub(super) fn plugins_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join("plugins")
}

/// The plugin directory the twin scripts live in.
fn plugin_dir() -> PathBuf {
    plugins_dir().join("lua/mermaid")
}

/// The Lua entry script the plugin-lua backend loads.
pub(super) fn lua_script() -> PathBuf {
    plugin_dir().join("init.lua")
}

/// The Nushell script the Lua port mirrors.
fn nu_script() -> PathBuf {
    plugins_dir().join("nu/mermaid/mod.nu")
}

/// An engine over `cwd` that has declared the mermaid script, on host services
/// whose display context publishes `width` as the viewport's column width.
pub(super) fn mermaid_engine(cwd: &Path, width: u16) -> Result<LuaEngine> {
    let services = HostServices::new(
        PluginConfig::default(),
        DisplayContext::new(width, json!(null)),
        cwd.join("agents"),
    );
    declared(LuaEngine::new(cwd, services)?, &lua_script())
}

/// The manifest the sibling `mod.nu` declares, read from the script itself: the
/// name, the version, the capability list, and the one tool with its name,
/// description, preview, redraw flag and parameters.
pub(super) fn nushell_manifest() -> Result<Value> {
    let text = std::fs::read_to_string(nu_script())?;
    let required = nu_string_list(&text, "required")?;
    let property = required
        .first()
        .ok_or("the Nushell tool must require one parameter")?
        .clone();
    let mut properties = Map::new();
    properties.insert(
        property,
        json!({
            "type": nu_string_after(&text, "properties: {", "type")?,
            "description": nu_string_after(&text, "properties: {", "description")?,
        }),
    );
    let redraw = nu_literal(&text, "redraw")? == "true";
    Ok(json!({
        "name": nu_string(&text, "name")?,
        "version": nu_string(&text, "version")?,
        "capabilities": nu_string_list(&text, "capabilities")?,
        "tools": [{
            "name": nu_string_after(&text, "tools: [", "name")?,
            "description": nu_string(&text, "description")?,
            "preview": nu_string(&text, "preview")?,
            "redraw": redraw,
            "parameters": {
                "type": nu_string_after(&text, "parameters: {", "type")?,
                "properties": Value::Object(properties),
                "required": required,
            },
        }],
    }))
}

// endregion: --- Fixtures

// region:    --- Test Support

/// Assert `message` is the three-line message the tool raised, as the model's
/// error record carries it: the engine's own sentence, the Lua runtime's
/// `runtime error:` lead-in, the three lines as the script wrote them, and then
/// the runtime's stack traceback of the raising call — nothing else.
pub(super) fn assert_rejection(message: &str, three_lines: &str) {
    let head = format!("the plugin did not evaluate: runtime error: {three_lines}");
    let Some(tail) = message.strip_prefix(&head) else {
        panic!("the rejection must open with `{head}`, got `{message}`");
    };
    assert!(
        tail.starts_with("\nstack traceback:\n"),
        "nothing the script wrote may follow the three lines, got `{tail}`"
    );
}

/// The message the failed call answers, as the model's error record carries it.
pub(super) async fn refusal(engine: &LuaEngine, content: &str) -> Result<String> {
    let failure = engine
        .eval_command(
            "render_mermaid",
            json!({ "content": content }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or_else(|| format!("the block `{content}` must not answer"))?;
    let record = ErrorRecord::from(&failure);
    assert_eq!(
        record.kind,
        ToolErrorKind::Other,
        "a script's own rejection is the engine's own failure, got {record:?}"
    );
    Ok(record.message)
}

/// Assert that two long texts are the same, reporting the first cell they differ
/// at rather than printing both whole.
pub(super) fn assert_same_text(actual: &str, expected: &str) {
    if actual == expected {
        return;
    }
    let at = actual
        .chars()
        .zip(expected.chars())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| actual.chars().count().min(expected.chars().count()));
    let window =
        |text: &str| -> String { text.chars().skip(at.saturating_sub(30)).take(60).collect() };
    panic!(
        "the texts differ from character {at}: declared `{}`, expected `{}`",
        window(actual),
        window(expected)
    );
}

/// The quoted string literal `key:` names in `text`.
fn nu_string(text: &str, key: &str) -> Result<String> {
    nu_string_after(text, "", key)
}

/// The quoted string literal `key:` names in the text after `anchor`.
///
/// The literal reads to the last quote on its own line. The Nushell script writes
/// `\"` and `\\` for the text they spell, and a quote the text carries inside it
/// it may write bare: the tool's description spells one in its Kanban line.
fn nu_string_after(text: &str, anchor: &str, key: &str) -> Result<String> {
    let start = text
        .find(anchor)
        .ok_or_else(|| format!("the Nushell script must declare `{anchor}`"))?;
    let marker = format!("{key}: \"");
    let from = text[start..]
        .find(&marker)
        .ok_or_else(|| format!("the Nushell script must declare a `{key}` string"))?
        + start
        + marker.len();
    let line = text[from..].split('\n').next().unwrap_or_default();
    let end = line
        .rfind('"')
        .ok_or_else(|| format!("the Nushell script's `{key}` literal must close"))?;
    Ok(decode_escapes(&line[..end]))
}

/// `text` with the Nushell script's `\"` and `\\` escapes decoded.
fn decode_escapes(text: &str) -> String {
    let mut decoded = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            decoded.push(character);
            continue;
        }
        decoded.push(characters.next().unwrap_or('\\'));
    }
    decoded
}

/// The bare word `key:` names in `text`: the literal a flag such as `redraw`
/// carries.
fn nu_literal(text: &str, key: &str) -> Result<String> {
    let marker = format!("{key}: ");
    let from = text
        .find(&marker)
        .ok_or_else(|| format!("the Nushell script must declare `{key}`"))?
        + marker.len();
    Ok(text[from..]
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect())
}

/// The bracketed string list `key:` names in `text`: every quoted name inside
/// the brackets, in order.
fn nu_string_list(text: &str, key: &str) -> Result<Vec<String>> {
    let marker = format!("{key}: [");
    let from = text
        .find(&marker)
        .ok_or_else(|| format!("the Nushell script must declare a `{key}` list"))?
        + marker.len();
    let end = text[from..]
        .find(']')
        .ok_or_else(|| format!("the Nushell script's `{key}` list must close"))?
        + from;
    Ok(text[from..end]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect())
}

// endregion: --- Test Support
