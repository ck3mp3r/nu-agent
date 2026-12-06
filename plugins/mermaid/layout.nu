# The layer of every node: the longest path into it from a root. A back edge is
# found by depth-first colouring and dropped before the walk, so a cycle layers
# like the chain it contains instead of growing without bound.
export def flow_layers [names: list, edges: list] {
    mut succ = {}
    for name in $names {
        $succ = ($succ | upsert $name [])
    }
    mut pairs = []
    for edge in $edges {
        let from = ($edge | get from)
        let to = ($edge | get to)
        if ($from in $names) and ($to in $names) {
            let at = ($pairs | length)
            $succ = (
                $succ | upsert $from (($succ | get -o $from | default []) | append {to: $to, at: $at})
            )
            $pairs = ($pairs | append {from: $from, to: $to})
        }
    }

    # Depth-first colouring: an edge into a grey node closes a cycle.
    mut color = {}
    for name in $names {
        $color = ($color | upsert $name 0)
    }
    mut back = []
    for start in $names {
        if ($color | get $start) != 0 { continue }
        $color = ($color | upsert $start 1)
        mut stack = [$start]
        while ($stack | is-not-empty) {
            let here = ($stack | last)
            let steps = ($succ | get -o $here | default [])
            mut pick = -1
            for index in 0..<($steps | length) {
                if $pick < 0 {
                    let candidate = ($steps | get $index | get to)
                    if ($color | get $candidate) == 0 { $pick = $index }
                }
            }
            if $pick >= 0 {
                let next = ($steps | get $pick | get to)
                $color = ($color | upsert $next 1)
                $stack = ($stack | append $next)
            } else {
                for step in $steps {
                    let candidate = ($step | get to)
                    if ($color | get $candidate) == 1 {
                        $back = ($back | append ($step | get at))
                    }
                }
                $color = ($color | upsert $here 2)
                $stack = ($stack | first (($stack | length) - 1))
            }
        }
    }

    # The remaining graph is acyclic: walk it in rank order and relax.
    mut indeg = {}
    for name in $names {
        $indeg = ($indeg | upsert $name 0)
    }
    mut forward = []
    for at in 0..<($pairs | length) {
        if ($at in $back) { continue }
        let pair = ($pairs | get $at)
        $forward = ($forward | append $pair)
        let to = ($pair | get to)
        $indeg = ($indeg | upsert $to (($indeg | get $to) + 1))
    }
    mut layer = {}
    for name in $names {
        $layer = ($layer | upsert $name 0)
    }
    mut queue = []
    for name in $names {
        if ($indeg | get $name) == 0 { $queue = ($queue | append $name) }
    }
    while ($queue | is-not-empty) {
        let here = ($queue | first)
        $queue = ($queue | skip 1)
        for pair in $forward {
            if ($pair | get from) != $here { continue }
            let to = ($pair | get to)
            let depth = (($layer | get $here) + 1)
            if $depth > ($layer | get $to) { $layer = ($layer | upsert $to $depth) }
            let left = (($indeg | get $to) - 1)
            $indeg = ($indeg | upsert $to $left)
            if $left == 0 { $queue = ($queue | append $to) }
        }
    }
    $layer
}

# The nodes of each layer, in the order the block first named them.
export def flow_columns [names: list, layer: record] {
    mut deepest = 0
    for name in $names {
        let at = ($layer | get $name)
        if $at > $deepest { $deepest = $at }
    }
    (
        0..$deepest
        | each { |at| ($names | where { |name| ($layer | get $name) == $at }) }
        | to json --raw
        | from json
    )
}
