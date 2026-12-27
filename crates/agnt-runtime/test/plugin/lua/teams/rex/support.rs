//! The shared fixtures of the Rex adapter's cases: the probe plugin over the
//! shipped `rex.lua` module, the markers its verbs carry, and the window answers
//! the stub hands back.

use serde_json::{Value, json};

use super::super::super::support::Result;
use super::super::fixtures::Rex;

// region:    --- Constants

/// The probe plugin over the shipped `rex.lua` module: it builds the port once
/// over the block marker the muxer resolution would hand it, and hands its verbs
/// and pane key to the host. The arguments bind in the alphabetical order of
/// their names, so each probe names its parameters in that order.
pub(super) const PROBE: &str = r#"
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

function probe_split_member(anchor, cwd)
    return port.split_member(anchor, cwd)
end

function probe_run_member(args, pane)
    return port.run_member(pane, args)
end

function probe_rebalance(panes)
    port.rebalance(panes)
    return "balanced"
end

function probe_close_member(pane)
    port.close_member(pane)
    return "closed"
end
"#;

/// The working directory the verbs pass to rex.
pub(super) const CWD: &str = "/work";

/// The block Rex names this session in: the marker the port is built over, and
/// the block the stub's own session lookup is asked about.
pub(super) const MARKER: &str = "blk-marker";

/// The session the stub's own inspection answers.
pub(super) const SESSION: &str = "sess-1";

// endregion: --- Constants

// region:    --- Fixtures

/// A rex stub whose session lookup answers the fixture session, and the marker the
/// environment names the block by.
pub(super) fn rex_stub(temp: &tempfile::TempDir) -> Result<Rex> {
    let rex = Rex::new(temp)?;
    rex.answer("block inspect session", &format!("session: {SESSION}\n"))?;
    Ok(rex)
}

/// The JSON `window new` answers with.
pub(super) fn created_json(window_id: &str, blocks: &[&str]) -> String {
    json!({ "window_id": window_id, "block_ids": blocks }).to_string()
}

/// The JSON `window inspect` answers with: one layer over `count` blocks.
pub(super) fn window_json(label: &str, count: usize) -> String {
    let blocks: Vec<usize> = (0..count).collect();
    json!({ "label": label, "layers": [{ "blocks": blocks }] }).to_string()
}

/// The three member launches a spawn hands `mount`, in member order.
pub(super) fn launched_members() -> Value {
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
pub(super) fn panes() -> Value {
    json!([
        { "pane_id": "blk-root", "member": "alpha-developer" },
        { "pane_id": "blk-split-2", "member": "alpha-researcher" },
        { "pane_id": "blk-split-1", "member": "alpha-reviewer" },
    ])
}

/// The words the add flow hands `run_member`: one member's daemon launch.
pub(super) fn daemon_args() -> Value {
    json!([
        "^agent",
        "a2a",
        "--agent",
        "researcher",
        "--name",
        "alpha-researcher"
    ])
}

/// The text `block inspect -s` answers for a block of the window `win-1`.
pub(super) fn block_in_window(block: &str) -> String {
    format!("block {block}\nwindow: win-1\nsession: {SESSION}\n")
}

/// A window `window inspect` answer over three blocks in a chain: the top split
/// gives its left side `ratio` of the space while its before side holds two blocks
/// and its after side one, and the split under it already gives each side its even
/// share. The asymmetry is the point: a resize to `2 / 3` can only be the before
/// side's share, where `1 / 3` would be the after side's.
pub(super) fn three_block_window(ratio: f64) -> String {
    let node = |block: &str, x: f64, width: f64| json!({ "rect": [x, 0.0, width, 1.0], "block_id": block });
    let half = ratio / 2.0;
    let listed: Vec<Value> = ["blk-1", "blk-2", "blk-3"]
        .iter()
        .map(|block| json!({ "block_id": block }))
        .collect();
    json!({
        "label": "Alpha",
        "layers": [{
            "blocks": listed,
            "layout": {
                "rect": [0, 0.0, 1.0, 1.0],
                "split": {
                    "direction": "horizontal",
                    "ratio": ratio,
                    "before": {
                        "rect": [0, 0.0, ratio, 1.0],
                        "split": {
                            "direction": "horizontal",
                            "ratio": 0.5,
                            "before": node("blk-1", 0.0, half),
                            "after": node("blk-2", half, half),
                        },
                    },
                    "after": node("blk-3", ratio, 1.0 - ratio),
                },
            },
        }],
    })
    .to_string()
}

/// The three panes the [`three_block_window`] layout holds, in block order.
pub(super) fn three_panes() -> Value {
    json!([
        { "pane_id": "blk-1", "member": "alpha-developer" },
        { "pane_id": "blk-2", "member": "alpha-researcher" },
        { "pane_id": "blk-3", "member": "alpha-reviewer" },
    ])
}

// endregion: --- Fixtures
