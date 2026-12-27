//! Where the plugin's files sit, and the pane-shaped data the state tests read and
//! write.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::super::support::Result;

// region:    --- Fixtures

/// The shipped plugin directory, from the workspace root this crate sits two
/// levels below.
pub(crate) fn plugins_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join("plugins")
}

/// The Lua entry script the plugin-lua backend loads.
pub(crate) fn lua_script() -> PathBuf {
    plugins_dir().join("lua/teams/init.lua")
}

/// The Nushell script the Lua port mirrors.
pub(crate) fn nu_script() -> PathBuf {
    plugins_dir().join("nu/teams/mod.nu")
}

/// The persona slugs the fixture persona directory holds, in sorted order: what
/// the host's `personas` setting answers. They are the defaults of no flow, so an
/// answer that carries them can only have read the directory.
pub(crate) const PERSONAS: [&str; 3] = ["analyst", "developer", "scribe"];

/// Write the fixture persona directory under `temp`, holding one `.md` file per
/// slug in `PERSONAS` and the agent chain file, which is not a persona, and
/// answer its path.
pub(crate) fn agents_dir(temp: &tempfile::TempDir) -> Result<PathBuf> {
    let dir = temp.path().join("agents");
    std::fs::create_dir_all(&dir)?;
    for slug in PERSONAS {
        std::fs::write(dir.join(format!("{slug}.md")), "---\nname: persona\n---\n")?;
    }
    std::fs::write(dir.join("AGENTS.md"), "---\nname: chain\n---\n")?;
    Ok(dir)
}

/// The state file the ladder resolves for `session` and `pane` under `cache`.
pub(crate) fn cache_file(cache: &Path, session: &str, pane: &str) -> PathBuf {
    cache
        .join("nu-agent")
        .join("teams")
        .join(format!("{session}:{pane}.json"))
}

/// The state file at `path`, parsed as JSON.
pub(crate) fn read_state(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}

/// Write `record` as the state file at `path`.
pub(crate) fn write_state(path: &Path, record: &Value) -> Result<()> {
    let dir = path.parent().ok_or("the state file has a directory")?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(path, record.to_string())?;
    Ok(())
}

/// The context record a lifecycle handler receives, carrying `agent` and
/// `model` as the producer hands an absent identity over: JSON null.
pub(crate) fn context_record(agent: Option<&str>, model: Option<&str>) -> Value {
    json!({
        "cwd": "/work",
        "prompt": "",
        "agent": agent,
        "model": model,
        "session_id": "session-1",
        "timestamp": "2026-12-26T00:00:00Z",
        "payload": Value::Null,
    })
}

// endregion: --- Fixtures
