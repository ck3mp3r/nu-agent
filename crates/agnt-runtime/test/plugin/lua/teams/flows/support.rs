//! Fixtures shared by the flow tests: the orchestrator pane the flows run in, the
//! persona directory they validate against, the herdr markers, and the member URL
//! files the readiness wait reads.

use std::path::Path;

use serde_json::{Value, json};

use super::super::super::support::Result;
use super::super::fixtures::{EnvGuard, PaneState, Rex};

// region:    --- Constants

/// The persona slugs the flow fixtures hold: the default list a spawn launches.
pub(crate) const PERSONAS: [&str; 3] = ["developer", "researcher", "reviewer"];

/// The herdr socket marker: set beside the pane marker when the session runs in
/// herdr.
pub(crate) const SOCKET: &str = "/tmp/herdr-flow.sock";

/// The herdr session marker: the first half of the pane key the state file is
/// named after.
pub(crate) const SESSION: &str = "session-flow";

/// The herdr workspace the calling pane runs in, and the workspace the herdr
/// fixtures answer `tab create` with: a spawn aims its tab at this one.
pub(crate) const WORKSPACE: &str = "ws-1";

/// The block Rex names the session in across the rex flow legs: the second half of
/// the pane key the state file is named after.
pub(crate) const REX_BLOCK: &str = "blk-rex-1";

/// The session the rex stub's own inspection answers.
pub(crate) const REX_SESSION: &str = "sess-1";

// endregion: --- Constants

// region:    --- Fixtures

/// Write a persona directory under `temp` holding the three default personas and
/// the agent chain file, and answer its path.
pub(crate) fn default_agents(temp: &tempfile::TempDir) -> Result<std::path::PathBuf> {
    let dir = temp.path().join("agents");
    std::fs::create_dir_all(&dir)?;
    for slug in PERSONAS {
        std::fs::write(dir.join(format!("{slug}.md")), "---\nname: persona\n---\n")?;
    }
    std::fs::write(dir.join("AGENTS.md"), "---\nname: chain\n---\n")?;
    Ok(dir)
}

/// The three markers a herdr session carries beside the pane id the [`PaneState`]
/// guard holds: the socket, the session name, and no REX_BLOCK, so the muxer
/// resolution picks herdr whatever the test run's own environment carries. The
/// workspace the caller pane runs in is the one the herdr fixtures answer
/// `tab create` with, so a spawn lands in the workspace it aimed at.
#[cfg(unix)]
pub(crate) fn herdr_markers() -> (EnvGuard, EnvGuard, EnvGuard, EnvGuard) {
    (
        EnvGuard::set("HERDR_SOCKET_PATH", SOCKET),
        EnvGuard::set("HERDR_SESSION", SESSION),
        EnvGuard::set("HERDR_WORKSPACE_ID", WORKSPACE),
        EnvGuard::remove("REX_BLOCK"),
    )
}

/// The six markers a rex session carries: the cache root `cache`, no herdr
/// marker, and `block` as the Rex block marker.
#[cfg(unix)]
pub(crate) fn rex_markers(cache: &Path, block: &str) -> [EnvGuard; 6] {
    [
        EnvGuard::set("NU_AGENT_CACHE_HOME", cache),
        EnvGuard::remove("HERDR_SOCKET_PATH"),
        EnvGuard::remove("HERDR_SESSION"),
        EnvGuard::remove("HERDR_PANE_ID"),
        EnvGuard::remove("HERDR_WORKSPACE_ID"),
        EnvGuard::set("REX_BLOCK", block),
    ]
}

/// A rex stub whose session lookup answers the fixture session.
#[cfg(unix)]
pub(crate) fn rex_stub(temp: &tempfile::TempDir) -> Result<Rex> {
    let rex = Rex::new(temp)?;
    rex.answer(
        "block inspect session",
        &format!("session: {REX_SESSION}\n"),
    )?;
    Ok(rex)
}

/// The text `block inspect -s` answers for `block`: the block, the window it sits
/// in and the session that window belongs to.
#[cfg(unix)]
pub(crate) fn block_in_window(block: &str) -> String {
    format!("block {block}\nwindow: win-1\nsession: {REX_SESSION}\n")
}

/// The window `window inspect` answers with over `blocks`: the chain the rex
/// `mount` leaves, its top split at `ratio` and every split under it already even.
#[cfg(unix)]
pub(crate) fn rex_window(label: &str, blocks: &[&str], ratio: f64) -> String {
    let listed: Vec<Value> = blocks
        .iter()
        .map(|block| json!({ "block_id": block }))
        .collect();
    json!({
        "label": label,
        "layers": [{ "blocks": listed, "layout": chain(blocks, ratio) }],
    })
    .to_string()
}

/// A layout chain over `blocks`: one block is its own node, and every more blocks
/// make one split whose `before` is the chain over the earlier blocks and whose
/// `after` is the last one. The top split takes `ratio`; the splits under it take
/// their even half.
#[cfg(unix)]
fn chain(blocks: &[&str], ratio: f64) -> Value {
    match blocks {
        [] => json!({ "rect": [0, 0.0, 1.0, 1.0] }),
        [only] => json!({ "rect": [0, 0.0, 1.0, 1.0], "block_id": only }),
        [rest @ .., last] => json!({
            "rect": [0, 0.0, 1.0, 1.0],
            "split": {
                "direction": "horizontal",
                "ratio": ratio,
                "before": chain(rest, 0.5),
                "after": { "rect": [ratio, 0.0, 1.0 - ratio, 1.0], "block_id": last },
            },
        }),
    }
}

/// Seed `pane` as an orchestrator session with no active team.
pub(crate) fn seed_orchestrator(pane: &PaneState) -> Result<()> {
    pane.seed(&json!({
        "agent": "orchestrator",
        "model": "gpt-5",
        "team": null,
    }))
}

/// Seed `pane` as an orchestrator session whose active team is `team`.
pub(crate) fn seed_team(pane: &PaneState, team: &Value) -> Result<()> {
    pane.seed(&json!({
        "agent": "orchestrator",
        "model": "gpt-5",
        "team": team,
    }))
}

/// The session's working directory as the port is handed it: the engine's cwd, as
/// the child resolves it.
pub(crate) fn session_cwd(temp: &tempfile::TempDir) -> Result<String> {
    Ok(temp.path().canonicalize()?.display().to_string())
}

/// The agents tree the plugin's readiness wait reads under `cache`: the subtree the
/// cache ladder resolves the member URL files in.
pub(crate) fn agents_tree(cache: &Path) -> std::path::PathBuf {
    cache.join("nu-agent").join("teams").join("agents")
}

/// Write one member's URL file into the agents tree `agents`, named after the
/// member.
pub(crate) fn write_member_url(agents: &Path, name: &str, url: &str) -> Result<()> {
    std::fs::create_dir_all(agents)?;
    std::fs::write(agents.join(format!("{name}.url")), url)?;
    Ok(())
}

/// The URL file one member's daemon publishes its address in.
pub(crate) fn member_url(agents: &Path, name: &str) -> std::path::PathBuf {
    agents.join(format!("{name}.url"))
}

/// Assert `stamp` is the timestamp shape the twin writes: `%Y-%m-%dT%H:%M:%S%:z`,
/// with the offset written `:HH:MM` after the date.
pub(crate) fn assert_timestamp(stamp: &str) {
    let bytes: Vec<char> = stamp.chars().collect();
    let shape = "dddd-dd-ddTdd:dd:dd+dd:dd";
    assert_eq!(
        bytes.len(),
        shape.len(),
        "the timestamp is `%Y-%m-%dT%H:%M:%S%:z`: {stamp}"
    );
    for (at, expected) in shape.chars().enumerate() {
        let got = bytes[at];
        let ok = match expected {
            'd' => got.is_ascii_digit(),
            '+' => got == '+' || got == '-',
            other => got == other,
        };
        assert!(ok, "the timestamp is `%Y-%m-%dT%H:%M:%S%:z`, got `{stamp}`");
    }
}

// endregion: --- Fixtures
