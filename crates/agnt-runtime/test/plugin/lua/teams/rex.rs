//! The Rex adapter and the muxer resolution: the port records the flows drive when
//! the session runs in Rex, and which port the environment selects.

use serde_json::{Value, json};

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{
    EnvGuard, Herdr, Rex, assert_argvs, calls_in, module_engine, probe_engine, raised_sentence,
};

// region:    --- Constants

/// The probe plugin over the shipped `rex.lua` module: it builds the port once,
/// as a flow does, and hands its verbs to the host. The arguments bind in the
/// alphabetical order of their names, so each probe names its parameters in that
/// order.
const PROBE: &str = r#"
plugin_manifest({ name = "rex-probe", version = "0.1.0", capabilities = {}, tools = {} })
local rex = require("rex")
local port = rex.port()

function probe_create(cwd, label) return port.create(label, cwd) end

function probe_mount(cwd, members, root_pane)
    return port.mount(root_pane, members, cwd)
end

function probe_verify(label, panes, roster)
    port.verify(label, panes, roster)
    return "verified"
end

function probe_close(window)
    port.close(window)
    return "closed"
end

function probe_abandon(window)
    return port.abandon(window)
end
"#;

/// The probe tails the muxer tests append to the shipped entry script: each one
/// resolves a port and hands its acknowledgment back, so the stub that recorded
/// the call names the port the environment selected.
const MUXER_PROBE: &str = "\nlocal muxer = require(\"muxer\")\nfunction probe_muxer()\n    local port = muxer.spawn()\n    port.abandon(\"ws-1\")\n    return \"resolved\"\nend\n";
const ADD_PROBE: &str = "\nlocal muxer = require(\"muxer\")\nfunction probe_muxer()\n    local port = muxer.add()\n    port.abandon(\"ws-1\")\n    return \"resolved\"\nend\n";
const REMOVE_PROBE: &str = "\nlocal muxer = require(\"muxer\")\nfunction probe_muxer()\n    local port = muxer.remove()\n    port.abandon(\"ws-1\")\n    return \"resolved\"\nend\n";

/// The working directory the verbs pass to rex.
const CWD: &str = "/work";

/// The block Rex names this session in: the marker the session lookup reads.
const MARKER: &str = "blk-marker";

/// The session the stub's own inspection answers.
const SESSION: &str = "sess-1";

// endregion: --- Constants

// region:    --- Tests

/// WHEN `create` is given a label and a cwd, THEN THE argv SHALL be the nu
/// twin's, and the stub's answer SHALL decode to the window, the session and the
/// root block.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_create_decodes_the_window() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let _marker = block_marker();
    rex.answer(
        "window new",
        &created_json("win-1", &["blk-root", "blk-other"]),
    )?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let created = engine
        .eval_command(
            "probe_create",
            json!({ "label": "alpha", "cwd": CWD }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        created,
        json!({ "tab_id": "win-1", "workspace_id": SESSION, "root_pane": "blk-root" }),
        "the answer must carry the window, the session and the first block"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", MARKER],
            &[
                "window",
                "new",
                "-s",
                SESSION,
                "alpha",
                "--focus=false",
                "-c",
                CWD,
                "--json",
            ],
        ],
    )?;
    Ok(())
}

/// WHEN `mount` is given three members, THEN THE splits SHALL carry the ratios
/// 33 and 50 with the leading caret dropped from members 2 and 3, member 1's
/// command SHALL go through `block call`, and the panes SHALL answer in member
/// order.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_mount_splits_and_writes_the_root_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let _marker = block_marker();
    rex.answer("block call", "written")?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let panes = engine
        .eval_command(
            "probe_mount",
            json!({ "cwd": CWD, "members": launched_members(), "root_pane": "blk-root" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        panes,
        json!([
            { "pane_id": "blk-root", "member": "alpha-developer" },
            { "pane_id": "blk-split-2", "member": "alpha-researcher" },
            { "pane_id": "blk-split-1", "member": "alpha-reviewer" },
        ]),
        "the panes must answer in the members' order, the splits from the last one back"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", MARKER],
            &[
                "split",
                "-s",
                SESSION,
                "-b",
                "blk-root",
                "--split",
                "right",
                "--ratio",
                "33",
                "--focus=false",
                "-c",
                CWD,
                "--json",
                "--",
                "agent",
                "a2a",
                "--agent",
                "researcher",
                "--name",
                "alpha-researcher",
            ],
            &[
                "split",
                "-s",
                SESSION,
                "-b",
                "blk-root",
                "--split",
                "right",
                "--ratio",
                "50",
                "--focus=false",
                "-c",
                CWD,
                "--json",
                "--",
                "agent",
                "a2a",
                "--agent",
                "reviewer",
                "--name",
                "alpha-reviewer",
            ],
            &[
                "block",
                "call",
                "-s",
                SESSION,
                "-b",
                "blk-root",
                "write",
                "{\"data\":\"^agent a2a --agent developer --name alpha-developer\\n\"}",
            ],
        ],
    )?;
    Ok(())
}

/// WHEN the window's label and block count match the roster, THEN `verify` SHALL
/// answer; WHEN either is off, THEN THE raise SHALL carry the mismatch sentence.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_verify_reads_the_window() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let _marker = block_marker();
    rex.answer(
        "block inspect",
        &format!("block blk-root\nwindow: win-1\nsession: {SESSION}\n"),
    )?;
    rex.answer("window inspect", &window_json("alpha", 3))?;
    let engine = module_engine(&temp, PROBE)?;
    let arguments = json!({
        "label": "alpha",
        "panes": panes(),
        "roster": ["developer", "researcher", "reviewer"],
    });

    // -- Exec
    let verified = engine
        .eval_command("probe_verify", arguments.clone(), EvalClass::Tool)
        .await?;
    rex.answer("window inspect", &window_json("beta", 2))?;
    let mismatch = engine
        .eval_command("probe_verify", arguments, EvalClass::Tool)
        .await
        .err()
        .ok_or("a window that does not match the roster must be refused")?;

    // -- Check
    assert_eq!(verified, json!("verified"));
    assert_eq!(
        raised_sentence(&mismatch)?,
        "rex window win-1 shows 2 blocks labelled beta; expected 3 under alpha"
    );
    Ok(())
}

/// WHEN the close exits non-zero, THEN `close` and `abandon` SHALL swallow it and
/// answer anyway; WHEN it succeeds, THEN `abandon` SHALL hand its acknowledgment
/// back.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_close_and_abandon() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let _marker = block_marker();
    rex.fail("window close", 7, Some("no such window"))?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let closed = engine
        .eval_command("probe_close", json!({ "window": "win-1" }), EvalClass::Tool)
        .await?;
    let torn_down = engine
        .eval_command(
            "probe_abandon",
            json!({ "window": "win-1" }),
            EvalClass::Tool,
        )
        .await?;
    rex.pass("window close")?;
    rex.answer("window close", "closed win-1")?;
    let abandoned = engine
        .eval_command(
            "probe_abandon",
            json!({ "window": "win-1" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        closed,
        json!("closed"),
        "a failed window close must not raise"
    );
    assert_eq!(
        torn_down,
        json!(null),
        "a failed tear-down hands nothing back and raises nothing"
    );
    assert_eq!(abandoned, json!("closed win-1"));
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", MARKER],
            &["window", "close", "-s", SESSION, "win-1"],
            &["window", "close", "-s", SESSION, "win-1"],
            &["window", "close", "-s", SESSION, "win-1"],
        ],
    )?;
    Ok(())
}

/// WHEN the herdr markers are both set, THEN THE spawn resolver SHALL pick herdr
/// even when REX_BLOCK is set too; WHEN only REX_BLOCK is set, THEN it SHALL pick
/// rex; WHEN neither is set, THEN it SHALL raise the detected refusal.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_muxer_resolves_from_the_environment() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    let rex = rex_stub(&temp)?;
    let engine = probe_engine(&temp, MUXER_PROBE)?;
    let _bare = no_markers();
    let herdr_markers = herdr_markers();

    // -- Exec
    let rex_marker = EnvGuard::set("REX_BLOCK", MARKER);
    let both = engine
        .eval_command("probe_muxer", json!({}), EvalClass::Tool)
        .await?;
    let by_herdr = calls_in(herdr.log())?;
    let by_rex = calls_in(rex.log())?;
    drop(herdr_markers);
    let only_rex = engine
        .eval_command("probe_muxer", json!({}), EvalClass::Tool)
        .await?;
    drop(rex_marker);
    let none = engine
        .eval_command("probe_muxer", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("a session in no multiplexer must be refused")?;

    // -- Check
    assert_eq!(both, json!("resolved"));
    assert_eq!(
        by_herdr,
        argvs(&[&["tab", "close", "ws-1"]]),
        "the herdr markers win over REX_BLOCK"
    );
    assert!(
        by_rex.is_empty(),
        "the rex port must not be built while herdr is selected: {by_rex:?}"
    );
    assert_eq!(only_rex, json!("resolved"));
    assert_eq!(
        calls_in(rex.log())?,
        argvs(&[
            &["block", "inspect", MARKER],
            &["window", "close", "-s", SESSION, "ws-1"],
        ]),
        "REX_BLOCK alone selects the rex port"
    );
    assert_eq!(raised_sentence(&none)?, "no supported multiplexer detected");
    Ok(())
}

/// WHEN only REX_BLOCK is set, THEN THE add and remove resolvers SHALL raise
/// their own refusals: neither flow can drive the rex port.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_add_and_remove_muxers_refuse_rex() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let _rex = rex_stub(&temp)?;
    let _bare = no_markers();
    let _marker = EnvGuard::set("REX_BLOCK", MARKER);
    let add = probe_engine(&temp, ADD_PROBE)?;
    let remove = probe_engine(&temp, REMOVE_PROBE)?;

    // -- Exec
    let adding = add
        .eval_command("probe_muxer", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("adding needs the herdr multiplexer")?;
    let removing = remove
        .eval_command("probe_muxer", json!({}), EvalClass::Tool)
        .await
        .err()
        .ok_or("removing needs the herdr multiplexer")?;

    // -- Check
    assert_eq!(
        raised_sentence(&adding)?,
        "adding a member needs the herdr multiplexer"
    );
    assert_eq!(
        raised_sentence(&removing)?,
        "removing a member needs the herdr multiplexer"
    );
    Ok(())
}

// endregion: --- Tests

// region:    --- Test Support

/// A rex stub whose session lookup answers the fixture session, and the marker the
/// environment names the block by.
fn rex_stub(temp: &tempfile::TempDir) -> Result<Rex> {
    let rex = Rex::new(temp)?;
    rex.answer("block inspect session", &format!("session: {SESSION}\n"))?;
    Ok(rex)
}

/// The two herdr markers, set for the guard's life: the socket and the pane id.
#[cfg(unix)]
fn herdr_markers() -> (EnvGuard, EnvGuard) {
    (
        EnvGuard::set("HERDR_SOCKET_PATH", "/tmp/herdr.sock"),
        EnvGuard::set("HERDR_PANE_ID", "pane-root"),
    )
}

/// The three markers the resolver reads, taken out for the guards' life: the test
/// run's own environment may carry the herdr markers, and no case may inherit a
/// marker it did not set.
#[cfg(unix)]
fn no_markers() -> (EnvGuard, EnvGuard, EnvGuard) {
    (
        EnvGuard::remove("HERDR_SOCKET_PATH"),
        EnvGuard::remove("HERDR_PANE_ID"),
        EnvGuard::remove("REX_BLOCK"),
    )
}

/// The rex block marker the session lookup reads, set for the guard's life.
#[cfg(unix)]
fn block_marker() -> EnvGuard {
    EnvGuard::set("REX_BLOCK", MARKER)
}

/// The JSON `window new` answers with.
fn created_json(window_id: &str, blocks: &[&str]) -> String {
    json!({ "window_id": window_id, "block_ids": blocks }).to_string()
}

/// The JSON `window inspect` answers with: one layer over `count` blocks.
fn window_json(label: &str, count: usize) -> String {
    let blocks: Vec<usize> = (0..count).collect();
    json!({ "label": label, "layers": [{ "blocks": blocks }] }).to_string()
}

/// The three member launches a spawn hands `mount`, in member order.
fn launched_members() -> Value {
    json!([
        {
            "member": "alpha-developer",
            "args": ["^agent", "a2a", "--agent", "developer", "--name", "alpha-developer"],
        },
        {
            "member": "alpha-researcher",
            "args": ["^agent", "a2a", "--agent", "researcher", "--name", "alpha-researcher"],
        },
        {
            "member": "alpha-reviewer",
            "args": ["^agent", "a2a", "--agent", "reviewer", "--name", "alpha-reviewer"],
        },
    ])
}

/// Three panes in member order, as a mount answers them.
fn panes() -> Value {
    json!([
        { "pane_id": "blk-root", "member": "alpha-developer" },
        { "pane_id": "blk-split-2", "member": "alpha-researcher" },
        { "pane_id": "blk-split-1", "member": "alpha-reviewer" },
    ])
}

/// `expected` as the argv log reads: one argv per call, each word a string.
fn argvs(expected: &[&[&str]]) -> Vec<Vec<String>> {
    expected
        .iter()
        .map(|argv| argv.iter().map(|word| (*word).to_string()).collect())
        .collect()
}

// endregion: --- Test Support
