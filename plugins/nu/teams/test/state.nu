# The teams port's cases: the multiplexer port the composition root resolves once
# at load, the pane key the state file is named after, and the refusals a session
# in no multiplexer — or a herdr pane with no session — reads. A plain nushell,
# with no host bridge: run it with `nu plugins/nu/teams/test/state.nu`.

use std/assert

# The plugin's entry file, absolute: the harness runs from anywhere, and the child
# cases load the very file the host loads.
let plugin = ($env.FILE_PWD | path join ".." | path join "mod.nu" | path expand)

# The markers the module's load reads, set before the source below: sourcing runs
# the composition root's `export-env` block, exactly as the host's own load does,
# so the port these cases drive is the herdr one.
$env.HERDR_SOCKET_PATH = "/tmp/herdr-teams.sock"
$env.HERDR_SESSION = "session-h"
$env.HERDR_PANE_ID = "pane-h"
$env.HERDR_WORKSPACE_ID = "w1"
$env.REX_BLOCK = null
let cache = (mktemp -d)
$env.NU_AGENT_CACHE_HOME = $cache

# The rex stub: the rex port reads its session off `rex block inspect` when the
# port is built, splits a block and reads a window layout, so a child that loads
# under the rex markers needs the binary on its PATH. Every call's argv lands in
# the log the child names in REX_LOG.
let bin = ($cache | path join "bin")
mkdir $bin
let rex = ($bin | path join "rex")
r#'
#!/bin/sh
if [ -n "$REX_LOG" ]; then
  line=''
  for arg in "$@"; do line="$line<$arg>"; done
  printf '%s\n' "$line" >> "$REX_LOG"
fi
case "$1 $2" in
  "block inspect") printf 'session: sess-1\nwindow: win-1\n' ;;
  "split -s") printf '{"block_ids":["blk-2"]}' ;;
  "window inspect") printf '{"label":"Alpha","layers":[{"blocks":[{"block_id":"blk-root"},{"block_id":"blk-2"},{"block_id":"blk-3"}],"layout":{"rect":[0,0,1,1],"split":{"direction":"horizontal","ratio":0.9,"before":{"rect":[0,0,0.9,1],"split":{"direction":"horizontal","ratio":0.5,"before":{"rect":[0,0,0.45,1],"block_id":"blk-root"},"after":{"rect":[0.45,0,0.45,1],"block_id":"blk-2"}}},"after":{"rect":[0.9,0,0.1,1],"block_id":"blk-3"}}}}]}' ;;
  "api call") printf '{"revision":9}' ;;
esac
exit 0
'# | save -f $rex
^chmod +x $rex

# The herdr stub: `tab create` answers the workspace the pane runs in, so a case
# that sets HERDR_WORKSPACE_ID reads it straight back off the answer. Every call's
# argv lands in the log the child names in HERDR_LOG.
let herdr_bin = ($bin | path join "herdr")
r#'
#!/bin/sh
if [ -n "$HERDR_LOG" ]; then
  line=''
  for arg in "$@"; do line="$line<$arg>"; done
  printf '%s\n' "$line" >> "$HERDR_LOG"
fi
case "$1 $2" in
  "tab create") printf '{"result":{"tab":{"tab_id":"tab-1","workspace_id":"%s"},"root_pane":{"pane_id":"pane-root"}}}' "$HERDR_WORKSPACE_ID" ;;
esac
exit 0
'# | save -f $herdr_bin
^chmod +x $herdr_bin

$env.PATH = ($env.PATH | prepend $bin)

source ../mod.nu

# Every case below is listed here, so a case that stops being called is a visible
# omission rather than a silent pass.
def main [] {
    test_state_path_keys_the_herdr_pane
    test_herdr_create_aims_the_tab_at_the_pane_workspace
    test_herdr_create_refuses_without_a_workspace
    test_rex_load_keys_the_rex_pane
    test_rex_member_verbs_drive_rex
    test_load_refuses_without_a_multiplexer
    test_load_refuses_a_herdr_pane_without_a_session
}

# ─── cases ─────────────────────────────────────────────────────────────────

# WHEN the plugin loads with the herdr markers, THEN the port SHALL carry the
# pane key the load resolved and the state file SHALL hang under that key.
def test_state_path_keys_the_herdr_pane [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    $env.NU_AGENT_CACHE_HOME = $root
    let file = ($root | path join "nu-agent" | path join "teams" | path join "session-h:pane-h.json")

    # -- Exec
    teams_state_write { agent: "maker", model: null, team: null }

    # -- Check
    assert equal ($env.TEAMS_PORT.pane) "session-h:pane-h" "the port carries the pane key the load resolved"
    assert equal (open $file | get agent) "maker" "the state file hangs under the pane key's own name"
}

# WHEN the herdr `create` runs in a pane of workspace `w1`, THEN the tab SHALL be
# created with `--workspace w1` — the workspace the pane runs in, whatever the UI
# focus sits on — and the answer SHALL name that workspace.
def test_herdr_create_aims_the_tab_at_the_pane_workspace [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let log = ($root | path join "herdr.log")
    let lines = (child_markers | append [
        "$env.HERDR_SOCKET_PATH = '/tmp/herdr-teams.sock'"
        "$env.HERDR_PANE_ID = 'pane-h'"
        "$env.HERDR_SESSION = 'session-h'"
        "$env.HERDR_WORKSPACE_ID = 'w1'"
        $"$env.NU_AGENT_CACHE_HOME = '($root)'"
        $"$env.HERDR_LOG = '($log)'"
        $"source ($plugin)"
        "print (do $env.TEAMS_PORT.create 'alpha' '/work' | get workspace_id)"
    ])

    # -- Exec
    let answer = (run_child $root "herdr-create" $lines)

    # -- Check
    assert equal ($answer.exit_code) 0 $answer.stderr
    assert equal (open $log | lines) [
        "<tab><create><--workspace><w1><--label><alpha><--cwd></work><--no-focus>"
    ] "the tab lands in the pane's own workspace"
    assert equal ($answer.stdout | str trim) "w1" "the answer names the workspace the tab landed in"
}

# WHEN the herdr `create` runs in a pane that names no HERDR_WORKSPACE_ID, THEN it
# SHALL refuse with one sentence naming the marker and SHALL make no herdr call.
def test_herdr_create_refuses_without_a_workspace [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let log = ($root | path join "herdr.log")
    let lines = (child_markers | append [
        "$env.HERDR_SOCKET_PATH = '/tmp/herdr-teams.sock'"
        "$env.HERDR_PANE_ID = 'pane-h'"
        "$env.HERDR_SESSION = 'session-h'"
        $"$env.NU_AGENT_CACHE_HOME = '($root)'"
        $"$env.HERDR_LOG = '($log)'"
        $"source ($plugin)"
        "do $env.TEAMS_PORT.create 'alpha' '/work'"
    ])

    # -- Exec
    let answer = (run_child $root "herdr-no-workspace" $lines)

    # -- Check
    assert not equal ($answer.exit_code) 0 "a herdr pane with no workspace must be refused"
    assert str contains $answer.stderr "the herdr pane state needs HERDR_WORKSPACE_ID" "the refusal names the marker the tab needs"
    assert not ($log | path exists) "a refused create makes no herdr call"
}

# WHEN the plugin loads with only REX_BLOCK set, THEN the rex port SHALL resolve at
# load and a written record SHALL land in the pane file the port's key names.
def test_rex_load_keys_the_rex_pane [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let file = ($root | path join "nu-agent" | path join "teams" | path join "rex:blk-rex-1.json")
    let lines = (child_markers | append [
        "$env.REX_BLOCK = 'blk-rex-1'"
        $"$env.NU_AGENT_CACHE_HOME = '($root)'"
        $"source ($plugin)"
        "teams_state_write { agent: 'maker', model: null, team: null }"
    ])

    # -- Exec
    let answer = (run_child $root "rex-load" $lines)

    # -- Check
    assert equal ($answer.exit_code) 0 $answer.stderr
    assert equal (open $file | get agent) "maker" "the rex port's own key names the state file"
}

# WHEN the rex port's member verbs are called, THEN each SHALL drive the rex
# binary: the split answers the new block, the daemon goes into that block's
# shell, the off split is resized to the share its before side holds — the side
# `session.resize_pane` takes its `ratio` from — and the block is closed.
def test_rex_member_verbs_drive_rex [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let log = ($root | path join "rex.log")
    let lines = (child_markers | append [
        "$env.REX_BLOCK = 'blk-rex-1'"
        $"$env.NU_AGENT_CACHE_HOME = '($root)'"
        $"$env.REX_LOG = '($log)'"
        $"source ($plugin)"
        "let port = $env.TEAMS_PORT"
        "print (do $port.split_member 'blk-root' '/work')"
        "do $port.run_member 'blk-2' ['^agent' 'a2a' '--agent' 'researcher' '--name' 'alpha-researcher']"
        "do $port.rebalance [{pane_id: 'blk-root', member: 'alpha-developer'}, {pane_id: 'blk-2', member: 'alpha-researcher'}, {pane_id: 'blk-3', member: 'alpha-reviewer'}]"
        "do $port.close_member 'blk-2'"
    ])

    # -- Exec
    let answer = (run_child $root "rex-verbs" $lines)

    # -- Check
    assert equal ($answer.exit_code) 0 $answer.stderr
    assert equal ($answer.stdout | lines | where {|line| $line != ""}) ["blk-2"] "the split answers the new block's id"
    assert equal (open $log | lines) [
        "<block><inspect><blk-rex-1>"
        "<split><-s><sess-1><-b><blk-root><--split><right><--ratio><50><--focus=false><-c></work><--json>"
        '<block><call><-s><sess-1><-b><blk-2><write><{"data":"^agent a2a --agent researcher --name alpha-researcher\n"}>'
        "<block><inspect><-s><sess-1><blk-root>"
        "<window><inspect><-s><sess-1><win-1><--json>"
        '<api><call><-s><sess-1><session.resize_pane><{"after_block_id":"blk-3","before_block_id":"blk-2","direction":"horizontal","ratio":0.6666666666666666}>'
        "<block><close><-s><sess-1><blk-2>"
    ] "the member verbs drive the rex binary, in the order the flows call them"
}

# WHEN the plugin loads with neither the herdr markers nor REX_BLOCK, THEN the load
# SHALL refuse with the muxer's own sentence.
def test_load_refuses_without_a_multiplexer [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let lines = (child_markers | append [
        "$env.REX_BLOCK = null"
        $"use ($plugin)"
    ])

    # -- Exec
    let answer = (run_child $root "no-muxer" $lines)

    # -- Check
    assert not equal ($answer.exit_code) 0 "a session in no multiplexer must be refused at load"
    assert str contains $answer.stderr "no supported multiplexer detected" "the load refusal is the muxer's own sentence"
}

# WHEN the herdr markers are set and HERDR_SESSION is missing, THEN the load SHALL
# refuse: no key names the state file.
def test_load_refuses_a_herdr_pane_without_a_session [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let lines = (child_markers | append [
        "$env.HERDR_SOCKET_PATH = '/tmp/herdr-teams.sock'"
        "$env.HERDR_PANE_ID = 'pane-h'"
        "$env.REX_BLOCK = null"
        $"use ($plugin)"
    ])

    # -- Exec
    let answer = (run_child $root "no-session" $lines)

    # -- Check
    assert not equal ($answer.exit_code) 0 "a herdr pane with no session must be refused at load"
    assert str contains $answer.stderr "the herdr pane state needs HERDR_SESSION" "the load refusal names the marker the pane key needs"
}

# ─── test support ──────────────────────────────────────────────────────────

# The lines every child script opens with: the harness's own herdr markers
# cleared, so a child's load sees only the markers its case names, and no herdr
# binary named ahead of the stub the harness puts on the PATH.
def child_markers [] {
    [
        "$env.HERDR_SOCKET_PATH = null"
        "$env.HERDR_PANE_ID = null"
        "$env.HERDR_SESSION = null"
        "$env.HERDR_WORKSPACE_ID = null"
        "$env.HERDR_BIN_PATH = null"
    ]
}

# Run `lines` as one child nushell and answer its exit code, what it wrote and what
# it failed with. The child loads the module itself: the port resolves once at
# load, so a case that reads another multiplexer needs its own load.
def run_child [root: string, name: string, lines: list] {
    let path = ($root | path join $"($name).nu")
    ($lines | str join "\n") | save -f $path
    ^nu --no-config-file $path | complete
}
