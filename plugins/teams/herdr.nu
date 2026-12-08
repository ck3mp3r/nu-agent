# ─── herdr ─────────────────────────────────────────────────────────────────

# What the child said, as one ANSI-free line of display material. A capture that
# cannot be read answers the empty string, so the failure sentence still names
# the command and the exit code alone.
def herdr_capture_text [paths: list] {
    let raw = ($paths | each {|path| try { open --raw $path } catch { "" } } | str join "\n")
    $raw | ansi strip | lines | each {|line| $line | str trim } | where {|line| $line != "" } | str join ' '
}

# One herdr command, fail-fast. The guard is `try`/`catch` around a child whose
# two streams are redirected into capture files: nothing it writes reaches the
# session's stream, and a non-zero exit raises one sentence carrying the
# command, the exit code and what the child said. The streams stay apart so a
# warning on stderr never lands in the JSON the verbs parse. The captured text
# is display material only — no verb routes on it.
def herdr_run [bin: string, args: list] {
    let out = (mktemp)
    let err = (mktemp)
    let answer = (try {
        ^$bin ...$args out> $out err> $err
        open --raw $out
    } catch {|failure|
        let code = ($failure.exit_code? | default "unknown")
        let said = (herdr_capture_text [$err $out])
        rm -f $out $err
        if $said == "" {
            error make { msg: $"herdr ($args | str join ' ') failed: exit ($code)" }
        }
        error make { msg: $"herdr ($args | str join ' ') failed: exit ($code): ($said)" }
    })
    rm -f $out $err
    $answer
}

# Closing is best-effort: the original failure is what the tool reports. The
# child's stderr is captured and dropped here, so the failure never reaches the
# session's stream. Its stdout is bound first and handed on as the verb's value:
# a child stream left unbound in the middle of a body drains to that same stream.
def herdr_close [bin: string, tab_id: string] {
    let capture = (mktemp)
    let answer = (try { ^$bin tab close $tab_id err> $capture } catch { })
    rm -f $capture
    $answer
}

# The herdr port: the muxer verbs the flows drive. `create` starts the
# workspace, `mount` fills it, `verify` checks the layout, `close` (best-effort)
# closes it for good, `abandon` tears it down best-effort.
export def herdr_port [] {
    let bin = ($env.HERDR_BIN_PATH? | default "herdr")
    {
        create: {|label: string, cwd: string|
            let created = (herdr_run $bin ["tab" "create" "--label" $label "--cwd" $cwd "--no-focus"] | from json)
            {
                tab_id: ($created.result.tab.tab_id)
                workspace_id: ($created.result.tab.workspace_id)
                root_pane: ($created.result.root_pane.pane_id)
            }
        }
        mount: {|root_pane: string, members: list, cwd: string|
            let count = ($members | length)
            let steps = (if $count > 1 { 1..($count - 1) } else { [] })
            let splits = ($steps | reduce --fold {right: $root_pane, panes: []} {|step, acc|
                let ratio = (1 / ($count - $step + 1))
                let split = (herdr_run $bin ["pane" "split" $acc.right "--direction" "right" "--ratio" ($ratio | into string) "--cwd" $cwd] | from json)
                let pane_id = ($split.result.pane.pane_id)
                {right: $pane_id, panes: ($acc.panes | append $pane_id)}
            })
            let pane_ids = ([$root_pane] | append $splits.panes)
            let panes = ($members | enumerate | each {|member|
                {pane_id: ($pane_ids | get $member.index), member: $member.item.member}
            })
            # The pane shell is nushell here, where a bare `agent` is the nushell
            # command; `^agent` runs the external binary that hosts the peer.
            $members | enumerate | each {|member|
                herdr_run $bin (["pane" "run" ($pane_ids | get $member.index)] ++ $member.item.args)
            }
            $panes
        }
        verify: {|label: string, panes: list, roster: list|
            let root_pane = ($panes | first | get pane_id)
            let count = ($roster | length)
            let layout = (herdr_run $bin ["pane" "layout" "--pane" $root_pane] | from json)
            let area_width = ($layout.result.layout.area.width)
            let target = ($area_width / $count)
            let widths = ($layout.result.layout.panes | each {|pane| {pane_id: $pane.pane_id, width: $pane.rect.width} })
            let failures = ($panes | each {|pane|
                let found = ($widths | where pane_id == $pane.pane_id | first)
                if $found == null {
                    {pane_id: $pane.pane_id, width: "missing"}
                } else if ((($found.width - $target) | math abs) > 1) {
                    {pane_id: $pane.pane_id, width: ($found.width | into string)}
                }
            } | compact)
            if not ($failures | is-empty) {
                error make { msg: $"pane widths are unequal: ($failures | to json -r); area width ($area_width), target ($target)" }
            }
        }
        close: {|tab_id: string|
            # the failure drains inside herdr_close; the close verb binds the acknowledgment and drops it
            let ack = (herdr_close $bin $tab_id)
        }
        abandon: {|tab_id: string|
            # the failure drains inside herdr_close; the abandon verb hands the acknowledgment back, unused
            herdr_close $bin $tab_id
        }
    }
}
