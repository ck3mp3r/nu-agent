//! The readiness half: the agents tree, the URL file reads and the roster-wide
//! wait, against a stub card server on a loopback port.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{CardServer, EnvGuard, module_engine, raised_sentence, refusing_url};

// region:    --- Constants

/// The probe plugin: a script that hands the shipped `readiness.lua` module to the
/// host. The arguments bind in the alphabetical order of their names, so each
/// probe names its parameters in that order.
const PROBE: &str = r#"
plugin_manifest({ name = "readiness-probe", version = "0.1.0", capabilities = {}, tools = {} })
local readiness = require("readiness")

function probe_agents_root() return readiness.agents_root() end

function probe_wait(deadline, interval, roster, team)
    return readiness.wait(team, roster, deadline, interval)
end
"#;

/// The team name the URL files carry: `<team>-<key>.url`.
const TEAM: &str = "alpha";

// endregion: --- Constants

// region:    --- Tests

/// WHEN every member's card answers 200 in the first round, THEN THE wait SHALL
/// answer the empty silent set, and the server SHALL have been asked once per
/// member.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_readiness_wait_answers_when_every_member_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let cards = CardServer::start()?;
    let agents = agents_tree(&cache);
    write_url(&agents, "developer", &format!("{}\n", cards.url()))?;
    write_url(&agents, "researcher", cards.url())?;
    write_url(&agents, "reviewer", cards.url())?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let silent = engine
        .eval_command(
            "probe_wait",
            json!({
                "deadline": 0,
                "interval": 0.05,
                "roster": ["developer", "researcher", "reviewer"],
                "team": TEAM,
            }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        silent,
        json!([]),
        "a roster that answers must leave nobody silent"
    );
    assert_eq!(
        cards.requests(),
        3,
        "one round asks every member's card once"
    );
    Ok(())
}

/// WHEN one member has no URL file, THEN THE wait SHALL raise the flows' sentence
/// naming it, and only the other members' cards SHALL have been asked.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_readiness_wait_names_a_member_without_a_url_file() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let cards = CardServer::start()?;
    let agents = agents_tree(&cache);
    write_url(&agents, "developer", cards.url())?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let failure = engine
        .eval_command(
            "probe_wait",
            json!({
                "deadline": 0,
                "interval": 0.05,
                "roster": ["developer", "beta"],
                "team": TEAM,
            }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a roster member that never answers must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "no agent card answered for beta within 0sec",
        "the sentence names the member that stayed silent"
    );
    assert_eq!(
        cards.requests(),
        1,
        "a member with no URL file is never asked"
    );
    Ok(())
}

/// WHEN one member's URL file names an address that refuses, THEN THE wait SHALL
/// name that member alone: the member whose card answers SHALL pass the round.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_readiness_wait_names_a_member_whose_address_refuses() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let cards = CardServer::start()?;
    let agents = agents_tree(&cache);
    write_url(&agents, "developer", cards.url())?;
    write_url(&agents, "beta", &refusing_url()?)?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let failure = engine
        .eval_command(
            "probe_wait",
            json!({
                "deadline": 0,
                "interval": 0.05,
                "roster": ["developer", "beta"],
                "team": TEAM,
            }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a stale address that refuses must be refused")?;

    // -- Check
    assert_eq!(
        raised_sentence(&failure)?,
        "no agent card answered for beta within 0sec",
        "only the member whose address refused stays silent"
    );
    assert_eq!(
        cards.requests(),
        1,
        "the fresh member's card was asked once"
    );
    Ok(())
}

/// WHEN a member's URL file appears while the wait runs, THEN THE wait SHALL
/// answer on the round that reads it, from one exec call that kept polling.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_readiness_wait_re_reads_the_url_file_each_round() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let cache = temp.path().join("cache");
    let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
    let cards = CardServer::start()?;
    let agents = agents_tree(&cache);
    write_url(&agents, "developer", cards.url())?;
    let engine = module_engine(&temp, PROBE)?;
    let late_file = agents.join("alpha-beta.url");
    let late_url = cards.url().to_string();
    let probe = cards.probe();
    let writer = std::thread::spawn(move || {
        while probe.requests() < 1 {
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(late_file, late_url)
    });

    // -- Exec
    let silent = engine
        .eval_command(
            "probe_wait",
            json!({
                "deadline": 2,
                "interval": 0.05,
                "roster": ["developer", "beta"],
                "team": TEAM,
            }),
            EvalClass::Tool,
        )
        .await?;
    writer
        .join()
        .map_err(|_| "the url writer thread must finish")??;

    // -- Check
    assert_eq!(
        silent,
        json!([]),
        "the wait must answer once the late member's card answers"
    );
    assert!(
        cards.requests() >= 3,
        "the rounds run inside the one exec call, each asking the ready member again: {}",
        cards.requests()
    );
    Ok(())
}

/// WHEN the cache ladder names a root, THEN THE agents tree SHALL be that root's
/// `nu-agent/teams/agents` subtree: the override first, then the XDG leg.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_readiness_agents_root_follows_the_cache_ladder() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = module_engine(&temp, PROBE)?;
    let cache = temp.path().join("cache");
    let xdg = temp.path().join("xdg");

    // -- Exec & Check
    let root = {
        let _root = EnvGuard::set("NU_AGENT_CACHE_HOME", &cache);
        engine
            .eval_command("probe_agents_root", json!({}), EvalClass::Tool)
            .await?
    };
    assert_eq!(
        root,
        json!(agents_tree(&cache).display().to_string()),
        "the override names the cache root the agents tree hangs under"
    );
    let xdg_root = {
        let _none = EnvGuard::remove("NU_AGENT_CACHE_HOME");
        let _xdg = EnvGuard::set("XDG_CACHE_HOME", &xdg);
        engine
            .eval_command("probe_agents_root", json!({}), EvalClass::Tool)
            .await?
    };
    assert_eq!(
        xdg_root,
        json!(agents_tree(&xdg).display().to_string()),
        "the XDG leg is the next rung of the same ladder"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// The agents tree the cache root `cache` resolves to.
fn agents_tree(cache: &Path) -> PathBuf {
    cache.join("nu-agent").join("teams").join("agents")
}

/// Write one member's URL file into `agents`.
fn write_url(agents: &Path, key: &str, url: &str) -> Result<()> {
    std::fs::create_dir_all(agents)?;
    std::fs::write(agents.join(format!("{TEAM}-{key}.url")), url)?;
    Ok(())
}

// endregion: --- Test Support
