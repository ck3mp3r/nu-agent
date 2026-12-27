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
$env.REX_BLOCK = null
let cache = (mktemp -d)
$env.NU_AGENT_CACHE_HOME = $cache

# The rex stub: the rex port reads its session off `rex block inspect` when the
# port is built, so a child that loads under the rex markers needs the binary on
# its PATH.
let bin = ($cache | path join "bin")
mkdir $bin
let rex = ($bin | path join "rex")
"#!/bin/sh\nprintf 'session: sess-1\\n'\n" | save -f $rex
^chmod +x $rex
$env.PATH = ($env.PATH | prepend $bin)

source ../mod.nu

# Every case below is listed here, so a case that stops being called is a visible
# omission rather than a silent pass.
def main [] {
    test_state_path_keys_the_herdr_pane
    test_rex_load_keys_the_rex_pane
    test_rex_member_verbs_refuse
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

# WHEN the rex port's member verbs are called, THEN each SHALL raise its pinned
# sentence: only the herdr port carries the split, resize and close verbs.
def test_rex_member_verbs_refuse [] {
    # -- Setup & Fixtures
    let root = (mktemp -d)
    let lines = (child_markers | append [
        "$env.REX_BLOCK = 'blk-rex-1'"
        $"$env.NU_AGENT_CACHE_HOME = '($root)'"
        $"source ($plugin)"
        "let port = $env.TEAMS_PORT"
        "print (try { do $port.split_member 'blk' '/tmp'; 'raised nothing' } catch {|err| $err.msg })"
        "print (try { do $port.run_member 'blk' ['x']; 'raised nothing' } catch {|err| $err.msg })"
        "print (try { do $port.rebalance []; 'raised nothing' } catch {|err| $err.msg })"
        "print (try { do $port.close_member 'blk'; 'raised nothing' } catch {|err| $err.msg })"
    ])

    # -- Exec
    let answer = (run_child $root "rex-verbs" $lines)

    # -- Check
    assert equal ($answer.exit_code) 0 $answer.stderr
    let raised = ($answer.stdout | lines | where {|line| $line != "" })
    assert equal $raised [
        "adding a member needs the herdr multiplexer"
        "adding a member needs the herdr multiplexer"
        "removing a member needs the herdr multiplexer"
        "removing a member needs the herdr multiplexer"
    ] "each rex member verb raises its pinned sentence"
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
# cleared, so a child's load sees only the markers its case names.
def child_markers [] {
    [
        "$env.HERDR_SOCKET_PATH = null"
        "$env.HERDR_PANE_ID = null"
        "$env.HERDR_SESSION = null"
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
