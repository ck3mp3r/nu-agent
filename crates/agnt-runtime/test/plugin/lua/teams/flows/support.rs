//! Fixtures shared by the flow tests: the orchestrator pane the flows run in, the
//! persona directory they validate against, the herdr markers, and the member URL
//! files the readiness wait reads.

use std::path::Path;

use serde_json::{Value, json};

use super::super::super::support::Result;
use super::super::fixtures::{EnvGuard, PaneState};

// region:    --- Constants

/// The persona slugs the flow fixtures hold: the default list a spawn launches.
pub(crate) const PERSONAS: [&str; 3] = ["developer", "researcher", "reviewer"];

/// The herdr socket marker: set beside the pane marker when the session runs in
/// herdr.
pub(crate) const SOCKET: &str = "/tmp/herdr-flow.sock";

/// The herdr session marker: the first half of the pane key the state file is
/// named after.
pub(crate) const SESSION: &str = "session-flow";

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
/// resolution picks herdr whatever the test run's own environment carries.
#[cfg(unix)]
pub(crate) fn herdr_markers() -> (EnvGuard, EnvGuard, EnvGuard) {
    (
        EnvGuard::set("HERDR_SOCKET_PATH", SOCKET),
        EnvGuard::set("HERDR_SESSION", SESSION),
        EnvGuard::remove("REX_BLOCK"),
    )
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
