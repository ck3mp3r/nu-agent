//! The Rex adapter: the port records the flows drive when the session runs in
//! Rex, and the refusals its member verbs answer.

use serde_json::{Value, json};

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{Rex, assert_argvs, module_engine, raised_sentence};

// region:    --- Constants

/// The probe plugin over the shipped `rex.lua` module: it builds the port once
/// over the block marker the muxer resolution would hand it, and hands its verbs
/// and pane key to the host. The arguments bind in the alphabetical order of
/// their names, so each probe names its parameters in that order.
const PROBE: &str = r#"
plugin_manifest({ name = "rex-probe", version = "0.1.0", capabilities = {}, tools = {} })
local rex = require("rex")
local port = rex.port("blk-marker")

function probe_pane() return port.pane end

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

function probe_split_member()
    port.split_member("blk-root", "/work")
    return "split"
end

function probe_run_member()
    port.run_member("blk-1", { "^agent" })
    return "ran"
end

function probe_rebalance()
    port.rebalance({})
    return "balanced"
end

function probe_close_member()
    port.close_member("blk-1")
    return "closed"
end
"#;

/// The working directory the verbs pass to rex.
const CWD: &str = "/work";

/// The block Rex names this session in: the marker the port is built over, and
/// the block the stub's own session lookup is asked about.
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

/// WHEN the rex port is built over a block, THEN THE pane key SHALL be
/// `rex:<block>`, and the four member verbs SHALL each refuse with the sentence
/// its flow reads.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_port_refuses_the_member_verbs() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let engine = module_engine(&temp, PROBE)?;
    let refusals = [
        (
            "probe_split_member",
            "adding a member needs the herdr multiplexer",
        ),
        (
            "probe_run_member",
            "adding a member needs the herdr multiplexer",
        ),
        (
            "probe_rebalance",
            "removing a member needs the herdr multiplexer",
        ),
        (
            "probe_close_member",
            "removing a member needs the herdr multiplexer",
        ),
    ];

    // -- Exec
    let pane = engine
        .eval_command("probe_pane", json!({}), EvalClass::Tool)
        .await?;
    let mut sentences = Vec::new();
    for (command, _) in refusals {
        let failure = engine
            .eval_command(command, json!({}), EvalClass::Tool)
            .await
            .err()
            .ok_or_else(|| {
                format!("`{command}` must refuse: the rex port carries no member verbs")
            })?;
        sentences.push(raised_sentence(&failure)?);
    }

    // -- Check
    assert_eq!(
        pane,
        json!(format!("rex:{MARKER}")),
        "the pane key the state file is named after is the block's own"
    );
    for ((command, expected), sentence) in refusals.into_iter().zip(sentences) {
        assert_eq!(
            sentence, expected,
            "`{command}` must raise the sentence its flow reads"
        );
    }
    assert_argvs(rex.log(), &[&["block", "inspect", MARKER]])?;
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

// endregion: --- Test Support
