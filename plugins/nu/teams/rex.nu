# ─── rex ───────────────────────────────────────────────────────────────────

# One rex command, fail-fast. The plugin engine's surface has no stream-capture
# command, so the guard is `try`/`catch`, like the herdr adapter: a non-zero
# exit carries the command and the child's failure.
def rex_run [args: list] {
    try {
        ^rex ...$args
    } catch {|err|
        error make { msg: $"rex ($args | str join ' ') failed: ($err.msg?) exit ($err.exit_code?)" }
    }
}

# Closing is best-effort: the original failure is what the tool reports. The
# child's stderr is captured and dropped here, so the failure never reaches the
# session's stream. Its stdout is bound first and handed on as the verb's value:
# a child stream left unbound in the middle of a body drains to that same stream.
def rex_close [session: string, window_id: string] {
    let capture = (mktemp)
    let answer = (try { ^rex window close -s $session $window_id err> $capture } catch { })
    rm -f $capture
    $answer
}

# The session this block belongs to, resolved once when the port is built. The
# text form is deliberate: `block inspect --json` carries every method and event
# schema (~100 KiB), which overruns the pipe a `try`-guarded external drains.
def rex_session [] {
    let text = (rex_run ["block" "inspect" $env.REX_BLOCK])
    $text | lines | where {|line| $line | str starts-with "session:"} | first | str replace "session: " ""
}

# The rex port: the muxer verbs the flows drive, scoped to this block's session,
# and the pane key the state file is named after. `window new` starts the labeled
# window and member 1's shell; members 2..N ride their splits, which rex executes
# directly as a program (not shell source), so a leading `^` is dropped from their
# command; member 1's command is written into its shell instead, where `^agent` is
# the external escape. `close` (best-effort) closes it for good, `abandon` tears it
# down best-effort. Each member verb answers its refusal instead: adding and
# removing a member drive the split, resize and close verbs only the herdr port
# carries.
export def rex_port [] {
    let session = (rex_session)
    let pane = $"rex:($env.REX_BLOCK)"
    {
        pane: $pane
        create: {|label: string, cwd: string|
            let created = (rex_run ["window" "new" "-s" $session $label "--focus=false" "-c" $cwd "--json"] | from json)
            {
                tab_id: ($created.window_id)
                workspace_id: ($session)
                root_pane: ($created.block_ids | first)
            }
        }
        mount: {|root_pane: string, members: list, cwd: string|
            let count = ($members | length)
            let steps = (if $count > 1 { 2..$count } else { [] })
            let splits = ($steps | reduce --fold [] {|index, acc|
                let pct = (100 / ($count - $index + 2) | math floor | into int)
                let member_args = ($members | get ($index - 1) | get args)
                let command = (if (($member_args | first) | str starts-with '^') {
                    ($member_args | skip 1 | prepend (($member_args | first) | str substring 1..))
                } else {
                    $member_args
                })
                let split = (rex_run (["split" "-s" $session "-b" $root_pane "--split" "right" "--ratio" ($pct | into string) "--focus=false" "-c" $cwd "--json" "--"] ++ $command) | from json)
                $acc | append ($split.block_ids | first)
            })
            let blocks = ([$root_pane] | append ($splits | reverse))
            let panes = ($members | enumerate | each {|member|
                {pane_id: ($blocks | get $member.index), member: $member.item.member}
            })
            let root_command = ((($members | get 0 | get args) | str join " ") + "\n")
            rex_run ["block" "call" "-s" $session "-b" $root_pane "write" (({data: $root_command} | to json -r))]
            $panes
        }
        verify: {|label: string, panes: list, roster: list|
            let root_block = ($panes | first | get pane_id)
            let block_text = (rex_run ["block" "inspect" "-s" $session $root_block])
            let window_id = ($block_text | lines | where {|line| $line | str starts-with "window:"} | first | str replace "window: " "")
            let info = (rex_run ["window" "inspect" "-s" $session $window_id "--json"] | from json)
            let blocks = ($info.layers | each {|layer| $layer.blocks | length} | math sum)
            let count = ($roster | length)
            if ($info.label != $label) or ($blocks != $count) {
                error make { msg: $"rex window ($window_id) shows ($blocks) blocks labelled ($info.label); expected ($count) under ($label)" }
            }
        }
        split_member: {|anchor_pane: string, cwd: string|
            error make { msg: "adding a member needs the herdr multiplexer" }
        }
        run_member: {|pane_id: string, args: list|
            error make { msg: "adding a member needs the herdr multiplexer" }
        }
        rebalance: {|panes: list|
            error make { msg: "removing a member needs the herdr multiplexer" }
        }
        close_member: {|pane_id: string|
            error make { msg: "removing a member needs the herdr multiplexer" }
        }
        close: {|workspace_id: string|
            # capture drains the close acknowledgment so it cannot reach the session output
            let closed = (rex_close $session $workspace_id)
        }
        abandon: {|workspace_id: string|
            rex_close $session $workspace_id
        }
    }
}
