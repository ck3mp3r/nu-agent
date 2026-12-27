# ─── rex ───────────────────────────────────────────────────────────────────

# One rex command, fail-fast. The plugin engine's surface has no stream-capture
# command, so the guard is `try`/`catch`, like the herdr adapter: a non-zero
# exit carries the command and the child's failure. The child's stdout is bound
# first and handed on as the verb's value: a child stream left unbound drains to
# the session's own output when the caller drops the verb's answer.
def rex_run [args: list] {
    try {
        let answer = (^rex ...$args)
        $answer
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

# The window a block sits in: the `window: ` line of the block's own inspection.
def rex_window_of [session: string, block: string] {
    let block_text = (rex_run ["block" "inspect" "-s" $session $block])
    let line = ($block_text | lines | where {|line| $line | str starts-with "window:"} | first)
    if $line == null {
        error make { msg: "rex block inspect answered no window line" }
    }
    $line | str replace "window: " ""
}

# Every block a layout node holds, in layout order: its own when it is a block, else
# both sides'.
def rex_layout_blocks [node: record] {
    if ($node.block_id? != null) {
        [$node.block_id]
    } else {
        (rex_layout_blocks $node.split.before) | append (rex_layout_blocks $node.split.after)
    }
}

# The block a layout node holds at its left edge.
def rex_layout_first [node: record] {
    if ($node.block_id? != null) { $node.block_id } else { rex_layout_first $node.split.before }
}

# The block a layout node holds at its right edge.
def rex_layout_last [node: record] {
    if ($node.block_id? != null) { $node.block_id } else { rex_layout_last $node.split.after }
}

# The layout tree a pane sits in: the layer of the window's inspection that holds the
# pane's block.
def rex_layout [session: string, pane_id: string] {
    let window_id = (rex_window_of $session $pane_id)
    let info = (rex_run ["window" "inspect" "-s" $session $window_id "--json"] | from json)
    let layer = ($info.layers | where {|layer| $layer.blocks | any {|block| $block.block_id == $pane_id} } | first)
    if $layer == null {
        error make { msg: $"pane ($pane_id) is missing from the layout" }
    }
    $layer.layout
}

# One split's share of the space: `session.resize_pane` moves the border the pair of
# blocks picks, so the left part's right edge and the right part's left edge name it.
# Its `ratio` is the share the BEFORE part gets — the opposite side from the
# `rex split --ratio` that made the split, which names the new block's share — so
# the target is the before part's share of the blocks.
def rex_balance_split [session: string, split: record] {
    let before = (rex_layout_blocks $split.before | length)
    let target = ($before / ($before + (rex_layout_blocks $split.after | length)))
    if ((($target - $split.ratio) | math abs) < 0.001) {
        return
    }
    let args = {
        after_block_id: (rex_layout_first $split.after)
        before_block_id: (rex_layout_last $split.before)
        direction: $split.direction
        ratio: $target
    }
    rex_run ["api" "call" "-s" $session "session.resize_pane" ($args | to json -r)]
}

# Even out every split of a layout tree, so every block ends up the same size.
def rex_balance_node [session: string, node: record] {
    if ($node.block_id? != null) {
        return
    }
    rex_balance_node $session $node.split.before
    rex_balance_node $session $node.split.after
    rex_balance_split $session $node.split
}

# Closing one block is best-effort, on the window close's shape: a block already
# gone is nothing to close, and the failure the flow reports is its own.
def rex_close_block [session: string, block_id: string] {
    let capture = (mktemp)
    let answer = (try { ^rex block close -s $session $block_id err> $capture } catch { })
    rm -f $capture
    $answer
}

# The rex port: the muxer verbs the flows drive, scoped to this block's session,
# and the pane key the state file is named after. `window new` starts the labeled
# window and member 1's shell; members 2..N ride their splits, which rex executes
# directly as a program (not shell source), so a leading `^` is dropped from their
# command; member 1's command is written into its shell instead, where `^agent` is
# the external escape. `rex split --ratio PCT` gives the new block — the after side
# — PCT percent of the split, so `mount` hands each split the share the members
# left still need. `close` (best-effort) closes the window for good, `abandon`
# tears it down best-effort. The add surface places one more daemon: `split_member`
# splits the chain's last block, `run_member` writes the daemon into it, `rebalance`
# restores equal widths, and `close_member` (best-effort) takes the block back out
# when the add cannot finish.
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
            let window_id = (rex_window_of $session $root_block)
            let info = (rex_run ["window" "inspect" "-s" $session $window_id "--json"] | from json)
            let blocks = ($info.layers | each {|layer| $layer.blocks | length} | math sum)
            let count = ($roster | length)
            if ($info.label != $label) or ($blocks != $count) {
                error make { msg: $"rex window ($window_id) shows ($blocks) blocks labelled ($info.label); expected ($count) under ($label)" }
            }
        }
        split_member: {|anchor_pane: string, cwd: string|
            # the ratio names the new block's own share and is a starting point only:
            # `rebalance` corrects every off split once the block exists
            let split = (rex_run ["split" "-s" $session "-b" $anchor_pane "--split" "right" "--ratio" "50" "--focus=false" "-c" $cwd "--json"] | from json)
            $split.block_ids | first
        }
        run_member: {|pane_id: string, args: list|
            # the block is a plain shell, so the daemon's words go into it the way
            # `mount` writes member 1's
            let command = ((($args | default []) | str join " ") + "\n")
            rex_run ["block" "call" "-s" $session "-b" $pane_id "write" (({data: $command} | to json -r))]
        }
        rebalance: {|panes: list|
            # every member must be one of the window's blocks, then every split gives
            # each side its share of the blocks
            let layout = (rex_layout $session ($panes | first | get pane_id))
            let held = (rex_layout_blocks $layout)
            for pane in $panes {
                if not ($pane.pane_id in $held) {
                    error make { msg: $"pane ($pane.pane_id) is missing from the layout" }
                }
            }
            rex_balance_node $session $layout
        }
        close_member: {|pane_id: string|
            # the failure drains inside rex_close_block; the verb binds the acknowledgment and drops it
            let closed = (rex_close_block $session $pane_id)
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
