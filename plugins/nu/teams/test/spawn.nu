# The teams spawn flow's cases: the flow drives the herdr port against a stub
# whose `tab create` answers a workspace other than the pane's own, so the
# foreign-workspace refusal is a failing case rather than a surprise. A plain
# nushell, with no host bridge: run it with `nu plugins/nu/teams/test/spawn.nu`.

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

# The herdr stub: `tab create` answers a workspace other than the pane's own, so
# a child that sets HERDR_WORKSPACE_ID reads a foreign answer straight off the
# tab the flow created. Every call's argv lands in the log the child names in
# HERDR_LOG.
let bin = ($cache | path join "bin")
mkdir $bin
let herdr_bin = ($bin | path join "herdr")
r#'
#!/bin/sh
if [ -n "$HERDR_LOG" ]; then
  line=''
  for arg in "$@"; do line="$line<$arg>"; done
  printf '%s\n' "$line" >> "$HERDR_LOG"
fi
case "$1 $2" in
  "tab create") printf '{"result":{"tab":{"tab_id":"tab-1","workspace_id":"w7"},"root_pane":{"pane_id":"pane-root"}}}' ;;
esac
exit 0
'# | save -f $herdr_bin
^chmod +x $herdr_bin

$env.PATH = ($env.PATH | prepend $bin)

source ../mod.nu

# Every case below is listed here, so a case that stops being called is a visible
# omission rather than a silent pass.
def main [] {
    test_spawn_refuses_a_tab_in_another_workspace
}

# ─── cases ─────────────────────────────────────────────────────────────────

# WHEN the answer of herdr `tab create` names a workspace other than
# HERDR_WORKSPACE_ID, THEN the spawn SHALL raise one sentence naming both
# workspaces, abandon the tab it made in one herdr call, and write no team.
def test_spawn_refuses_a_tab_in_another_workspace [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let log = ($root | path join "herdr.log")
    let file = ($root | path join "nu-agent" | path join "teams" | path join "session-h:pane-h.json")
    let lines = (child_markers | append [
        "$env.HERDR_SOCKET_PATH = '/tmp/herdr-teams.sock'"
        "$env.HERDR_PANE_ID = 'pane-h'"
        "$env.HERDR_SESSION = 'session-h'"
        "$env.HERDR_WORKSPACE_ID = 'w1'"
        $"$env.NU_AGENT_CACHE_HOME = '($root)'"
        $"$env.HERDR_LOG = '($log)'"
        r#'
def agent-config [key: string] {
    if $key == "personas" {
        { personas: ["developer" "researcher" "reviewer"] }
    } else {
        { "a2a-enabled": true }
    }
}
'#
        $"source ($plugin)"
        "teams_state_write { agent: 'orchestrator', model: null, team: null }"
        # The refusal is printed plainly: the fancy error renderer wraps a long
        # sentence across lines, and the case reads the sentence whole off stderr.
        r#'
try {
    team_spawn_flow 'alpha'
} catch {|failure|
    print --stderr $failure.msg
    exit 1
}
'#
    ])

    # -- Exec
    let answer = (run_child $root "spawn-foreign-workspace" $lines)

    # -- Check
    assert not equal ($answer.exit_code) 0 "a tab in another workspace must be refused"
    assert str contains $answer.stderr "the tab landed in workspace w7, not the pane's workspace w1" "the refusal names both workspaces"
    assert equal (open $log | lines) [
        $"<tab><create><--workspace><w1><--label><alpha><--cwd><($env.PWD)><--no-focus>"
        "<tab><close><tab-1>"
    ] "the flow creates the tab in the pane's workspace and abandons it"
    assert equal (open $file | get team) null "a refused spawn writes no team"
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
