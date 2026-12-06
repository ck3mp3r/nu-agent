# The flowchart family's entry point: the block's direction, and the graph the
# layout draws. The statement grammar lives in grammar.nu, the container pass in
# containers.nu, so this module only routes a block through them.
use grammar.nu *
use containers.nu *

# The statement splitter is the flowchart grammar's own; sequence diagrams read a
# block through it too, so it stays reachable from this family's module.
export use grammar.nu statements_of

# The graph a flowchart block declares: its direction, its nodes in first-seen
# order, their labels, its edges, and (for a block carrying containers) its
# nested container records. `null` answers a block this renderer does not accept,
# so the caller draws the verbatim source instead of a wrong picture.
export def parse_flowchart [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { return null }
    let words = ($statements | first | str replace --all --regex '\s+' " " | split row " ")
    let head = ($words | first)
    let state = ($head == "stateDiagram-v2")
    if (not $state) and ($head != "graph") and ($head != "flowchart") { return null }
    let written = (
        if $state {
            "TB"
        } else if ($words | length) > 1 {
            $words.1 | str uppercase
        } else {
            "TB"
        }
    )
    let dir = (if $written == "TD" { "TB" } else { $written })
    if not ($dir in $FLOW_DIRECTIONS) { return null }
    let rest = (($statements | skip 1) | to json --raw | from json)

    if $state {
        # A composite `state <id> { ... }` scope pairs its braces the way a
        # container pairs its `end`, and its members draw through the same wall
        # boxes: the tree reader, the id rules and the cluster pass are shared, the
        # statements read with the state grammar and `[*]` named for the scope that
        # declares it.
        let tree = (flow_tree_of true $rest)
        if ($tree == null) { return null }
        let owners = (flow_owners_of true $tree)
        let built = (flow_group_of true $dir $tree false "" $owners [])
        if ($built == null) { return null }
        let nodes = ($built | get nodes)
        if ($nodes | is-empty) { return null }
        return {
            dir: $dir
            state: true
            nodes: $nodes
            edges: ($built | get edges)
            clusters: ($built | get clusters)
        }
    }
    # A container line opens a scope `end` closes; the tree reader nests them to
    # any depth and rejects the block on any malformed pairing, an unknown
    # `direction` argument, a `direction` line outside a container, a duplicate
    # container id, or a container id that is also declared a member.
    let tree = (flow_tree_of false $rest)
    if ($tree == null) { return null }
    if not (($tree | get children) | is-empty) {
        let owners = (flow_owners_of false $tree)
        let built = (flow_group_of false $dir $tree false "" $owners [])
        if ($built == null) { return null }
        return {
            dir: $dir
            state: false
            nodes: ($built | get nodes)
            edges: ($built | get edges)
            clusters: ($built | get clusters)
        }
    }
    let kept = ($tree | get own | each { |entry| $entry | get text })
    let plain = (flow_graph_of false "" $kept)
    if ($plain == null) { return null }
    let nodes = ($plain | get nodes)
    if ($nodes | is-empty) { return null }
    let labelled = (flow_labelled false $nodes ($plain | get named))
    {dir: $dir, state: false, nodes: $labelled, edges: ($plain | get edges)}
}
