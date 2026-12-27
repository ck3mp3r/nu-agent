//! The Rex port's member verbs: the split the add flow makes, the daemon it
//! writes into the new block, the rebalance that evens the splits out, and the
//! block close the add and remove flows take back.

use serde_json::json;

use crate::plugin::engine::EvalClass;

use super::super::super::support::Result;
use super::super::fixtures::{assert_argvs, module_engine, raised_sentence};
use super::support::{
    CWD, MARKER, PROBE, SESSION, block_in_window, daemon_args, rex_stub, three_block_window,
    three_panes,
};

// region:    --- Tests

/// WHEN `split_member` is given the chain's last block and a cwd, THEN THE argv
/// SHALL be the twin's, and the stub's answer SHALL give the new block's id.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_split_member_answers_the_new_block() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let split = engine
        .eval_command(
            "probe_split_member",
            json!({ "anchor": "blk-root", "cwd": CWD }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        split,
        json!("blk-split-1"),
        "the new block's id is what the split answers"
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
                "50",
                "--focus=false",
                "-c",
                CWD,
                "--json",
            ],
        ],
    )?;
    Ok(())
}

/// WHEN `run_member` is given a block and the member's daemon words, THEN THE whole
/// command SHALL be written into that block's shell, the way `mount` writes member
/// 1's.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_run_member_writes_the_command() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    rex.answer("block call", "{\"bytes_written\":47}")?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let ran = engine
        .eval_command(
            "probe_run_member",
            json!({ "args": daemon_args(), "pane": "blk-split-1" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        ran,
        json!("{\"bytes_written\":47}"),
        "the write's own answer is what the verb hands back"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", MARKER],
            &[
                "block",
                "call",
                "-s",
                SESSION,
                "-b",
                "blk-split-1",
                "write",
                "{\"data\":\"^agent a2a --agent researcher --name alpha-researcher\\n\"}",
            ],
        ],
    )?;
    Ok(())
}

/// WHEN `rebalance` walks a window whose top split sits off its even share, THEN THE
/// one off split SHALL be resized to the share its before side holds — the side
/// `session.resize_pane` takes its `ratio` from — the even split beside it SHALL be
/// left alone, and a pane the layout does not hold SHALL refuse.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_rebalance_resizes_each_off_split() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    rex.answer("block inspect", &block_in_window("blk-root"))?;
    rex.answer("window inspect", &three_block_window(0.9))?;
    rex.answer("api call", "{\"revision\":9}")?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let balanced = engine
        .eval_command(
            "probe_rebalance",
            json!({ "panes": three_panes() }),
            EvalClass::Tool,
        )
        .await?;
    let missing = engine
        .eval_command(
            "probe_rebalance",
            json!({ "panes": [
                { "pane_id": "blk-1", "member": "alpha-developer" },
                { "pane_id": "blk-ghost", "member": "alpha-researcher" },
            ] }),
            EvalClass::Tool,
        )
        .await
        .err()
        .ok_or("a pane the layout does not hold must be refused")?;

    // -- Check
    assert_eq!(balanced, json!("balanced"));
    assert_eq!(
        raised_sentence(&missing)?,
        "pane blk-ghost is missing from the layout"
    );
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", MARKER],
            &["block", "inspect", "-s", SESSION, "blk-1"],
            &["window", "inspect", "-s", SESSION, "win-1", "--json"],
            &[
                "api",
                "call",
                "-s",
                SESSION,
                "session.resize_pane",
                "{\"after_block_id\":\"blk-3\",\"before_block_id\":\"blk-2\",\"direction\":\"horizontal\",\"ratio\":0.66666666666666663}",
            ],
            &["block", "inspect", "-s", SESSION, "blk-1"],
            &["window", "inspect", "-s", SESSION, "win-1", "--json"],
        ],
    )?;
    Ok(())
}

/// WHEN `close_member` is given a block, THEN THE argv SHALL close it; WHEN the
/// close fails, THEN the verb SHALL swallow it, as the herdr pane close does.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn test_plugin_lua_teams_rex_close_member_is_best_effort() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let rex = rex_stub(&temp)?;
    rex.fail("block close", 7, Some("no such block"))?;
    let engine = module_engine(&temp, PROBE)?;

    // -- Exec
    let failed = engine
        .eval_command(
            "probe_close_member",
            json!({ "pane": "blk-1" }),
            EvalClass::Tool,
        )
        .await?;
    rex.pass("block close")?;
    let closed = engine
        .eval_command(
            "probe_close_member",
            json!({ "pane": "blk-2" }),
            EvalClass::Tool,
        )
        .await?;

    // -- Check
    assert_eq!(
        failed,
        json!("closed"),
        "a failed block close must not raise"
    );
    assert_eq!(closed, json!("closed"));
    assert_argvs(
        rex.log(),
        &[
            &["block", "inspect", MARKER],
            &["block", "close", "-s", SESSION, "blk-1"],
            &["block", "close", "-s", SESSION, "blk-2"],
        ],
    )?;
    Ok(())
}

// endregion: --- Tests
