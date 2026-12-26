# The c4 family: the five `C4*` headers, the typed boxes with their label, tech and
# description rows, the `System_Boundary` containers, and the `Rel` edges. The parser
# answers the flowchart's own graph record shape, so the card draws through the landed
# layered walk with the multi-row box painter and the container walls.
use core.nu *
use grammar *
use ladder.nu [flow_cluster_cards flow_line_fit]
use rows-tb *

# The box keywords the family draws. Every `_Ext` form is the keyword beside it with
# the flag dropped: it draws the same box.
const C4_NODES = [
    "Person"
    "System"
    "SystemDb"
    "SystemQueue"
    "Container"
    "ContainerDb"
    "ContainerQueue"
]

# A label as the card shows it: trimmed, and the quotes a quoted argument wraps
# stripped.
def c4_label [text: string] {
    let written = ($text | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    if $quoted { $written | str substring 1..<(($written | str length) - 1) } else { $written }
}

# The arguments a call statement carries: split on the commas that stand outside its
# quotes, each trimmed. `null` answers a statement that is no call.
def c4_args_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<kw>[A-Za-z_][A-Za-z0-9_]*)\s*\((?<args>.*)\)\s*$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    mut args = []
    mut held = ""
    mut quoted = false
    for ch in (($parsed.0 | get args) | split chars) {
        if $ch == '"' { $quoted = (not $quoted); $held = $held + $ch; continue }
        if $ch == "," and not $quoted {
            $args = ($args | append ($held | str trim))
            $held = ""
            continue
        }
        $held = $held + $ch
    }
    if $held != "" or ($args | length) > 0 { $args = ($args | append ($held | str trim)) }
    {kw: ($parsed.0 | get kw), args: $args}
}

# The node record one C4 box statement declares, or `null` for a statement that names
# no box this renderer draws. The box is titled with its alias and its rows carry the
# label, then the `tech` of a `Container` form, then the description — an argument the
# statement leaves out, or writes empty, keeps its row out.
def c4_node_of [statement: string] {
    let call = (c4_args_of $statement)
    if $call == null { return null }
    let kw = ($call | get kw)
    let base = (if ($kw | str ends-with "_Ext") { $kw | str substring 0..<(($kw | str length) - 4) } else { $kw })
    if not ($base in $C4_NODES) { return null }
    let args = ($call | get args)
    if ($args | length) < 2 { return null }
    let alias = (c4_label ($args | get 0))
    if $alias == "" { return null }
    let labelled = (c4_label ($args | get 1))
    let container = ($base | str starts-with "Container")
    let tech = (if $container and ($args | length) > 2 { c4_label ($args | get 2) } else { "" })
    let desc_at = (if $container { 3 } else { 2 })
    let desc = (if ($args | length) > $desc_at { c4_label ($args | get $desc_at) } else { "" })
    mut rows = []
    for text in [$labelled $tech $desc] {
        if $text != "" { $rows = ($rows | append {kind: "text", text: $text}) }
    }
    {name: $alias, label: $alias, shape: "", bar: "", rows: $rows}
}

# The container keywords a boundary block opens with. Each pairs with `}` the same way
# and draws the same container walls and title.
const C4_BOUNDARIES = ["System_Boundary" "Enterprise_Boundary" "Container_Boundary"]

# The relation forms: the keywords and the ends and side anchors each names. A directed
# form keeps the arrow at its target and records the side it prefers at the end it
# names; `Rel_D` is mermaid's alias of `Rel_B`.
const C4_RELATIONS = [
    {kw: "Rel", from_end: "none", to_end: "arrow", from_side: "", to_side: ""}
    {kw: "BiRel", from_end: "arrow", to_end: "arrow", from_side: "", to_side: ""}
    {kw: "Rel_R", from_end: "none", to_end: "arrow", from_side: "R", to_side: ""}
    {kw: "Rel_L", from_end: "none", to_end: "arrow", from_side: "L", to_side: ""}
    {kw: "Rel_B", from_end: "none", to_end: "arrow", from_side: "", to_side: "B"}
    {kw: "Rel_D", from_end: "none", to_end: "arrow", from_side: "", to_side: "B"}
]

# The boundary header a statement opens: the alias and the label its title carries, or
# `null` for a statement that opens no boundary.
def c4_boundary_of [statement: string] {
    let trimmed = ($statement | str trim)
    if not ($trimmed | str ends-with "{") { return null }
    let head = ($trimmed | str substring 0..<(($trimmed | str length) - 1) | str trim)
    let call = (c4_args_of $head)
    if $call == null { return null }
    if not (($call | get kw) in $C4_BOUNDARIES) { return null }
    let args = ($call | get args)
    if ($args | length) < 1 { return null }
    let alias = (c4_label ($args | get 0))
    if $alias == "" { return null }
    let title = (if ($args | length) > 1 { c4_label ($args | get 1) } else { "" })
    {id: $alias, title: (if $title == "" { $alias } else { $title })}
}

# The edge a `Rel` statement declares — the plain form, `BiRel` with its arrow at both
# ends, and the four directed variants with the side they name. The five-argument
# form's tech and description are accepted and ignored. `null` answers a statement
# that declares no relation.
def c4_rel_of [statement: string] {
    let call = (c4_args_of $statement)
    if $call == null { return null }
    let held = ($C4_RELATIONS | where { |one| ($one | get kw) == ($call | get kw) } | first)
    if ($held | is-empty) { return null }
    let args = ($call | get args)
    if ($args | length) < 3 { return {bad: true} }
    let from = (c4_label ($args | get 0))
    let to = (c4_label ($args | get 1))
    if $from == "" or $to == "" { return {bad: true} }
    {
        from: $from
        to: $to
        label: (c4_label ($args | get 2))
        from_end: ($held | get from_end)
        to_end: ($held | get to_end)
        from_side: ($held | get from_side)
        to_side: ($held | get to_side)
    }
}

# The id one relation end carries at a scope: the node's own id where its scope is that
# scope, and the child container's id where the node stands below it.
def c4_lifted [name: string, chain: list, depth: int] {
    if ($chain | length) == $depth { return $name }
    $chain | get $depth
}

# One scope's record: the boxes and containers it holds in declaration order, the edges
# it owns, and the records of the scopes nested inside it.
def c4_scope_of [key: string, clusters: list, boxes: list, edges: list] {
    let own = ($boxes | where { |one| (($one | get chain) | str join "/") == $key })
    let kids = (
        $clusters
        | where { |one| ((($one | get path) | take ((($one | get path) | length) - 1)) | str join "/") == $key }
    )
    let shown = (
        ($own | each { |one| {order: ($one | get order), node: ($one | get node)} })
        | append (
            $kids | each { |one|
                {order: ($one | get order), node: {name: ($one | get id), label: ($one | get title), shape: "", bar: "", rows: []}}
            }
        )
        | sort-by order
        | each { |one| $one | get node }
    )
    let below = (
        $kids | each { |one|
            let sub = (c4_scope_of (($one | get path) | str join "/") $clusters $boxes $edges)
            {
                id: ($one | get id)
                title: ($one | get title)
                dir: "TB"
                state: false
                nodes: ($sub | get nodes)
                edges: ($sub | get edges)
                clusters: ($sub | get clusters)
            }
        }
    )
    let mine = ($edges | where { |one| (($one | get chain) | str join "/") == $key } | each { |one| $one | get edge })
    {nodes: $shown, edges: $mine, clusters: $below}
}

# The graph a c4 block declares: its boxes with their rows, the `System_Boundary`
# containers they nest in, and the `Rel` edges, each drawn in the deepest scope that
# holds both of its ends. Every reject names the statement as written, its physical
# line, and the family the header declared.
export def parse_c4 [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let family = ($header | split row " " | first)
    if not ($family in ["C4Context" "C4Container" "C4Component" "C4Dynamic" "C4Deployment"]) {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    let body = (($statements | skip 1) | to json --raw | from json)
    mut boxes = []
    mut clusters = []
    mut relations = []
    mut chain = []
    mut open_line = 0
    mut open_text = ""
    mut order = 0
    for entry in $body {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        if $statement == "}" {
            if ($chain | is-empty) {
                error make { msg: $"  line ($line): ($statement)\n  why: no boundary to close" }
            }
            $chain = ($chain | take (($chain | length) - 1))
            continue
        }
        if ($statement | str starts-with "title ") { continue }
        let boundary = (c4_boundary_of $statement)
        if $boundary != null {
            let id = ($boundary | get id)
            let path = ($chain | append $id)
            $clusters = ($clusters | append {id: $id, title: ($boundary | get title), path: $path, order: $order})
            $order = $order + 1
            $chain = $path
            $open_line = $line
            $open_text = $statement
            continue
        }
        let node = (c4_node_of $statement)
        if $node != null {
            $boxes = ($boxes | append {chain: $chain, order: $order, node: $node})
            $order = $order + 1
            continue
        }
        let rel = (c4_rel_of $statement)
        if $rel != null and ($rel | get -o bad | default false) {
            error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
        }
        if $rel != null {
            $relations = (
                $relations
                | append {
                    from: ($rel | get from)
                    to: ($rel | get to)
                    label: ($rel | get label)
                    from_end: ($rel | get from_end)
                    to_end: ($rel | get to_end)
                    from_side: ($rel | get from_side)
                    to_side: ($rel | get to_side)
                    line: $line
                    statement: $statement
                }
            )
            continue
        }
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    if not ($chain | is-empty) {
        error make { msg: $"  line ($open_line): ($open_text)\n  why: boundary never closed" }
    }
    let cluster_ids = ($clusters | each { |one| $one | get id })
    let boxes = $boxes
    let clusters = $clusters
    let edges = (
        $relations
        | each { |one|
            let from = ($one | get from)
            let to = ($one | get to)
            let from_chain = (c4_chain_of $from $boxes $clusters $cluster_ids)
            let to_chain = (c4_chain_of $to $boxes $clusters $cluster_ids)
            if $from_chain == null {
                error make { msg: $"  line ($one | get line): ($one | get statement)\n  why: the id ($from) is not declared" }
            }
            if $to_chain == null {
                error make { msg: $"  line ($one | get line): ($one | get statement)\n  why: the id ($to) is not declared" }
            }
            if $from == $to {
                error make { msg: $"  line ($one | get line): ($one | get statement)\n  why: the edge connects ($from) to itself" }
            }
            let shared = (c4_shared_depth $from_chain $to_chain)
            {
                chain: ($from_chain | take $shared)
                edge: {
                    from: (c4_lifted $from $from_chain $shared)
                    to: (c4_lifted $to $to_chain $shared)
                    label: ($one | get label)
                    dashed: false
                    thick: false
                    from_end: ($one | get from_end)
                    to_end: ($one | get to_end)
                    from_side: ($one | get from_side)
                    to_side: ($one | get to_side)
                }
            }
        }
    )
    let root = (c4_scope_of "" $clusters $boxes $edges)
    if (($root | get nodes) | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no nodes declared" }
    }
    let graph = {
        dir: "TB"
        state: false
        nodes: ($root | get nodes)
        edges: ($root | get edges)
        clusters: ($root | get clusters)
    }
    $graph
}

# The chain of boundary ids the box or boundary `name` stands in — the root's own boxes
# an empty chain, a box inside `b1/b2` the chain `[b1 b2]`, a boundary the chain of its
# parent scope. `null` answers an id no statement declared.
def c4_chain_of [name: string, boxes: list, clusters: list, cluster_ids: list] {
    let box = ($boxes | where { |one| ($one | get node | get name) == $name } | first)
    if not ($box | is-empty) { return ($box | get chain) }
    if ($name in $cluster_ids) {
        let held = ($clusters | where { |one| ($one | get id) == $name } | first)
        let path = ($held | get path)
        return ($path | take (($path | length) - 1))
    }
    null
}

# How deep the scope two chains share reaches: the count of leading boundary ids they
# have in common.
def c4_shared_depth [one: list, two: list] {
    let most = ([($one | length) ($two | length)] | math min)
    mut at = 0
    while $at < $most {
        if ($one | get $at) != ($two | get $at) { break }
        $at = $at + 1
    }
    $at
}

# The card for a c4 block: the container cards baked, the layered vertical card the
# graph draws, every line held to the width when the drawing stands wider, and the
# verbatim source for a block this renderer does not accept — the parse throws at the
# line it rejects.
export def render_c4 [content: string, width: int] {
    let parsed = (try { parse_c4 $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let graph = ($parsed | to json --raw | from json)
    let graph = (flow_cluster_cards $graph $width)
    let lines = (flow_rows_tb $graph false)
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}

