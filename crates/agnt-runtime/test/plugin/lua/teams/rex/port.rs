//! The Rex port's own records: the window `create` starts, the splits `mount`
//! makes, the layout `verify` reads, the best-effort closes, and the pane key the
//! state file is named after.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_argvs, module_engine, raised_sentence};
use super::support::{
    CWD, MARKER, PROBE, SESSION, created_json, launched_members, panes, rex_stub, window_json,
};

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
/// `rex:<block>`.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_port_keys_the_pane() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let pane = engine
        .eval_command("probe_pane", json!({}), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(
        pane,
        json!(format!("rex:{MARKER}")),
        "the pane key the state file is named after is the block's own"
    );
    assert_argvs(rex.log(), &[&["block", "inspect", MARKER]])?;
    Ok(())
}

// endregion: --- Tests
