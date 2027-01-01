//! The herdr adapter: the port records the flows drive, and the run helper's
//! failure contract, against a stub binary that records every argv.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::support::Result;
use super::fixtures::{
    EnvGuard, Herdr, assert_argvs, calls_in, launches, layout, module_engine, panes,
    raised_sentence,
};

// region:    --- Constants

/// The probe plugin: a script that hands the shipped `herdr.lua` module's verbs to
/// the host. The arguments bind in the alphabetical order of their names, so each
/// probe names its parameters in that order.
const PROBE: &str = r#"
plugin_manifest({ name = "herdr-probe", version = "0.1.0", capabilities = {}, tools = {} })
local herdr = require("herdr")

function probe_create(cwd, label) return herdr.create(label, cwd) end

function probe_mount(cwd, members, root_pane)
    return herdr.mount(root_pane, members, cwd)
end

function probe_verify(panes, roster)
    herdr.verify("alpha", panes, roster)
    return "verified"
end

function probe_rebalance(panes)
    herdr.rebalance(panes)
    return "done"
end

function probe_close_member(pane)
    herdr.close_member(pane)
    return "closed"
end

function probe_close(tab)
    herdr.close(tab)
    return "closed"
end

function probe_abandon(tab)
    return herdr.abandon(tab)
end
"#;

/// The working directory the verbs pass to herdr.
const CWD: &str = "/work";

// endregion: --- Constants

// region:    --- Tests

/// WHEN `create` is given a label with a space in it and a cwd, THEN THE argv
/// SHALL be the nu twin's — aimed at the workspace the calling pane runs in — and
/// the stub's answer SHALL decode to its tab, workspace and root pane.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_create_decodes_the_workspace() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_create("tab-7", "ws-2", "pane-root")?;
    let _workspace = EnvGuard::set("HERDR_WORKSPACE_ID", "ws-1");
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let created = engine
        .eval_command(
            "probe_create",
            json!({ "label": "team alpha", "cwd": CWD }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        created,
        json!({ "tab_id": "tab-7", "workspace_id": "ws-2", "root_pane": "pane-root" }),
        "the answer must carry the three fields the flows hold"
    );
    assert_argvs(
        herdr.log(),
        &[&[
            "tab",
            "create",
            "--workspace",
            "ws-1",
            "--label",
            "team alpha",
            "--cwd",
            CWD,
            "--no-focus",
        ]],
    )?;
    Ok(())
}

/// WHEN the pane names no HERDR_WORKSPACE_ID, THEN `create` SHALL refuse with one
/// sentence naming the marker and SHALL call herdr not at all.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_create_refuses_without_a_workspace() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    let _workspace = EnvGuard::remove("HERDR_WORKSPACE_ID");
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let refused = engine
        .eval_command(
            "probe_create",
            json!({ "label": "alpha", "cwd": CWD }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a pane with no workspace must be refused")?;

    // -- Check
    let sentence = raised_sentence(&refused)?;
    assert_eq!(sentence, "the herdr pane state needs HERDR_WORKSPACE_ID");
    assert!(calls_in(herdr.log())?.is_empty(), "herdr was called");
    Ok(())
}

/// WHEN `mount` is given three members, THEN THE port SHALL split twice from the
/// right edge with the ratios 1/3 and 1/2, run the three daemons in their own
/// panes, and answer the panes in the members' order.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_mount_splits_and_runs_each_member() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let mounted = engine
        .eval_command(
            "probe_mount",
            json!({ "cwd": CWD, "members": launches(), "root_pane": "pane-root" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        mounted,
        json!([
            { "pane_id": "pane-root", "member": "alpha-developer" },
            { "pane_id": "pane-1", "member": "alpha-researcher" },
            { "pane_id": "pane-2", "member": "alpha-reviewer" },
        ]),
        "the panes must answer in the members' order"
    );
    assert_argvs(
        herdr.log(),
        &[
            &[
                "pane",
                "split",
                "pane-root",
                "--direction",
                "right",
                "--ratio",
                "0.3333333333333333",
                "--cwd",
                CWD,
            ],
            &[
                "pane",
                "split",
                "pane-1",
                "--direction",
                "right",
                "--ratio",
                "0.5",
                "--cwd",
                CWD,
            ],
            &[
                "pane",
                "run",
                "pane-root",
                "^agent",
                "a2a",
                "--agent",
                "developer",
                "--name",
                "alpha-developer",
            ],
            &[
                "pane",
                "run",
                "pane-1",
                "^agent",
                "a2a",
                "--agent",
                "researcher",
                "--name",
                "alpha-researcher",
            ],
            &[
                "pane",
                "run",
                "pane-2",
                "^agent",
                "a2a",
                "--agent",
                "reviewer",
                "--name",
                "alpha-reviewer",
            ],
        ],
    )?;
    Ok(())
}

/// WHEN a mount step exits 3 and says something, THEN THE call SHALL raise the
/// sentence naming the command, the exit code and what the child said; WHEN what
/// it said carries an SGR sequence and empty lines, THEN THE captured text SHALL
/// be the stripped, trimmed, space-joined line.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_run_raises_the_command_and_the_exit_code() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.fail("pane split", 3, Some("herdr: pane gone"))?;
    let engine = module_engine(&temp, PROBE)?;
    let arguments = json!({ "cwd": CWD, "members": launches(), "root_pane": "pane-root" });

    // -- Exec
    let said = engine
        .eval_command("probe_mount", arguments.clone(), EvalClass::Tool)
        .await
        .err()
        .ok_or("a failing split must raise")?;
    herdr.fail(
        "pane split",
        3,
        Some("\u{1b}[31mherdr: pane gone\u{1b}[0m\n\n  try again  \n"),
    )?;
    let colored = engine
        .eval_command("probe_mount", arguments, EvalClass::Tool)
        .await
        .err()
        .ok_or("a failing split must raise")?;

    // -- Check
    assert_eq!(
        raised_sentence(&said)?,
        "herdr pane split pane-root --direction right --ratio 0.3333333333333333 --cwd /work \
         failed: exit 3: herdr: pane gone"
    );
    assert_eq!(
        raised_sentence(&colored)?,
        "herdr pane split pane-root --direction right --ratio 0.3333333333333333 --cwd /work \
         failed: exit 3: herdr: pane gone try again",
        "the capture text drops the SGR sequences and the empty lines, and trims each line"
    );
    Ok(())
}

/// WHEN a mount step exits silently, THEN THE sentence SHALL name the command and
/// the exit code alone; and WHEN the child answers something that is not JSON,
/// THEN THE failure SHALL be the decoder's own.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_run_raises_a_silent_child_and_refuses_bad_json() -> Result<()>
{
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.fail("pane split", 3, None)?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let silent = engine
        .eval_command(
            "probe_mount",
            json!({ "cwd": CWD, "members": launches(), "root_pane": "pane-root" }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a failing split must raise")?;
    herdr.fail("pane split", 0, None)?;
    herdr.answer("tab create", "not json")?;
    let broken = engine
        .eval_command(
            "probe_create",
            json!({ "label": "alpha", "cwd": CWD }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("an answer that is not JSON must raise")?;

    // -- Check
    assert_eq!(
        raised_sentence(&silent)?,
        "herdr pane split pane-root --direction right --ratio 0.3333333333333333 --cwd /work \
         failed: exit 3",
        "a silent child leaves the sentence at the exit code"
    );
    assert_eq!(
        raised_sentence(&broken)?,
        "invalid JSON at byte 1: a number is missing",
        "an answer the decoder cannot read fails the call"
    );
    Ok(())
}

/// WHEN every pane's width sits within 1 of the equal share of the area, THEN
/// `verify` SHALL answer; WHEN one pane is off or missing, THEN THE raise SHALL
/// name them with the area width and the target.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_verify_reads_the_widths() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_layout(&layout(&[
        ("pane-root", 39),
        ("pane-1", 40),
        ("pane-2", 41),
    ]))?;
    let engine = module_engine(&temp, PROBE)?;
    let arguments = json!({ "panes": panes(), "roster": ["developer", "researcher", "reviewer"] });

    // -- Exec
    let verified = engine
        .eval_command("probe_verify", arguments.clone(), EvalClass::Tool)
        .await?;
    herdr.answer_layout(&layout(&[("pane-root", 40), ("pane-1", 60)]))?;
    let unequal = engine
        .eval_command("probe_verify", arguments, EvalClass::Tool)
        .await
        .err()
        .ok_or("an unequal layout must raise")?;

    // -- Check
    assert_eq!(verified, json!("verified"));
    assert_eq!(
        raised_sentence(&unequal)?,
        "pane widths are unequal: [{\"pane_id\":\"pane-1\",\"width\":\"60\"},\
         {\"pane_id\":\"pane-2\",\"width\":\"missing\"}]; area width 120, target 40.0"
    );
    Ok(())
}

/// WHEN `rebalance` reads a layout, THEN it SHALL drive a growing split from the
/// pane it names with direction right, a shrinking split from the right member
/// with direction left, and skip a delta under 0.001.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_rebalance_drives_each_split_from_its_side() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer_layout(&json!({
        "result": {
            "layout": {
                "area": { "width": 120 },
                "panes": [
                    { "pane_id": "pane-root", "rect": { "x": 0, "y": 0, "width": 30 } },
                    { "pane_id": "pane-1", "rect": { "x": 30, "y": 0, "width": 60 } },
                    { "pane_id": "pane-2", "rect": { "x": 90, "y": 0, "width": 30 } },
                ],
                "splits": [
                    { "rect": { "x": 0, "y": 0 }, "ratio": 0.25 },
                    { "rect": { "x": 30, "y": 0 }, "ratio": 0.6 },
                    { "rect": { "x": 90, "y": 0 }, "ratio": 0.9995 },
                ],
            }
        }
    }))?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let answer = engine
        .eval_command(
            "probe_rebalance",
            json!({ "panes": panes() }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(answer, json!("done"));
    assert_argvs(
        herdr.log(),
        &[
            &["pane", "layout", "--pane", "pane-root"],
            &[
                "pane",
                "resize",
                "--direction",
                "right",
                "--amount",
                "0.08333333333333331",
                "--pane",
                "pane-root",
            ],
            &[
                "pane",
                "resize",
                "--direction",
                "left",
                "--amount",
                "0.09999999999999998",
                "--pane",
                "pane-2",
            ],
        ],
    )?;
    Ok(())
}

/// WHEN a close exits non-zero, THEN `close` and `close_member` SHALL swallow it
/// and answer anyway.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_close_verbs_swallow_a_failure() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.fail("tab close", 7, Some("no such tab"))?;
    herdr.fail("pane close", 7, Some("no such pane"))?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let closed = engine
        .eval_command("probe_close", json!({ "tab": "tab-7" }), EvalClass::Tool)
        .await?;
    let dropped = engine
        .eval_command(
            "probe_close_member",
            json!({ "pane": "pane-2" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(closed, json!("closed"), "a failed tab close must not raise");
    assert_eq!(
        dropped,
        json!("closed"),
        "a failed pane close must not raise"
    );
    assert_argvs(
        herdr.log(),
        &[&["tab", "close", "tab-7"], &["pane", "close", "pane-2"]],
    )?;
    Ok(())
}

/// WHEN `abandon` runs, THEN THE acknowledgment the child printed SHALL come back.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_herdr_abandon_hands_the_answer_back() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let herdr = Herdr::new(&temp)?;
    herdr.answer("tab close", "closed tab-7")?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let answer = engine
        .eval_command("probe_abandon", json!({ "tab": "tab-7" }), EvalClass::Tool)
        .await?;

    // -- Check
    assert_eq!(answer, json!("closed tab-7"));
    assert_argvs(herdr.log(), &[&["tab", "close", "tab-7"]])?;
    Ok(())
}

// endregion: --- Tests
