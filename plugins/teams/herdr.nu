# ─── herdr ─────────────────────────────────────────────────────────────────

# One herdr command, fail-fast. The plugin engine's surface has no `complete`,
# so the guard is `try`/`catch`: a non-zero exit carries the command and the
# child's failure, and the child's stderr still reaches the session's stream.
def herdr_run [bin: string, args: list] {
    try {
        ^$bin ...$args
    } catch {|err|
        error make { msg: $"herdr ($args | str join ' ') failed: ($err.msg?) exit ($err.exit_code?)" }
    }
}

# Closing is best-effort: the original failure is what the tool reports.
def herdr_close [bin: string, tab_id: string] {
    try { ^$bin tab close $tab_id } catch { }
}

# The herdr port: the muxer verbs the flows drive. `create` starts the
# workspace, `mount` fills it, `verify` checks the layout, `close` (fail-fast)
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
        close: {|workspace_id: string|
            # capture drains the close acknowledgment so it cannot reach the session output
            let closed = (herdr_run $bin ["tab" "close" $workspace_id])
        }
        abandon: {|workspace_id: string|
            herdr_close $bin $workspace_id
        }
    }
}
