# The flowchart family's entry point: the block's direction, and the graph the
# layout draws. The statement grammar lives in grammar/, the endpoint forms it
# reads in endpoints.nu, the container pass in containers.nu, so this module only
# routes a block through them.
use grammar *
use containers.nu *

# The statement splitter is the flowchart grammar's own; sequence diagrams read a
# block through it too, so it stays reachable from this family's module.
export use grammar statements_of

# The graph a flowchart block declares: its direction, its nodes in first-seen
# order, their labels, its edges, and (for a block carrying containers) its
# nested container records. A block this renderer does not accept throws, carrying
# the statement it rejected and that statement's number, so the caller fails the
# call with the cause instead of drawing a wrong picture.
export def parse_flowchart [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let words = ($header | str replace --all --regex '\s+' " " | split row " ")
    let family = ($words | first)
    let state = (($family == "stateDiagram") or ($family == "stateDiagram-v2"))
    let usecase = ($family == "usecase")
    let architecture = (($family == "architecture-beta") or ($family == "architecture"))
    let agentflow = (($family == "agentflow-beta") or ($family == "agentflow"))
    if (not $state) and ($family != "graph") and ($family != "flowchart") and ($family != "swimlane") and (not $usecase) and (not $architecture) and (not $agentflow) {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    let written = (
        if $state or $architecture {
            "TB"
        } else if ($words | length) > 1 {
            $words.1 | str uppercase
        } else {
            "TB"
        }
    )
    let dir = (if $written == "TD" { "TB" } else { $written })
    if not ($dir in $FLOW_DIRECTIONS) {
        error make { msg: $"  line ($header_line): ($header)\n  why: unknown direction ($written)" }
    }
    if $architecture and ($words | length) > 1 {
        error make { msg: $"  line ($header_line): ($header)\n  why: unknown direction ($words.1 | str uppercase)" }
    }
    let rest = (
        if $usecase {
            usecase_of (($statements | skip 1) | to json --raw | from json)
        } else if $architecture {
            architecture_of (($statements | skip 1) | to json --raw | from json) $family
        } else if $agentflow {
            agentflow_of (($statements | skip 1) | to json --raw | from json) $family
        } else {
            ($statements | skip 1) | to json --raw | from json
        }
    )

    if $state {
        # A composite `state <id> { ... }` scope pairs its braces the way a
        # container pairs its `end`, and its members draw through the same wall
        # boxes: the tree reader, the id rules and the cluster pass are shared, the
        # statements read with the state grammar and `[*]` named for the scope that
        # declares it.
        let tree = (flow_tree_of true $rest)
        let owners = (flow_owners_of true $tree)
        let built = (flow_group_of $state $family $dir $tree false "" $owners [] $header_line)
        let nodes = ($built | get nodes)
        if ($nodes | is-empty) {
            error make { msg: $"  line ($header_line): ($header)\n  why: no states declared" }
        }
        return (flow_noted {
            dir: $dir
            state: true
            nodes: $nodes
            edges: ($built | get edges)
            clusters: ($built | get clusters)
        } ($built | get -o notes | default []))
    }
    # A container line opens a scope `end` closes; the tree reader nests them to
    # any depth and rejects the block on any malformed pairing, an unknown
    # `direction` argument, a `direction` line outside a container, a duplicate
    # container id, or a container id that is also declared a member.
    let tree = (flow_tree_of false $rest)
    if not (($tree | get children) | is-empty) {
        let owners = (flow_owners_of false $tree)
        let built = (flow_group_of $state $family $dir $tree false "" $owners [] $header_line)
        return {
            dir: $dir
            state: false
            nodes: ($built | get nodes)
            edges: ($built | get edges)
            clusters: ($built | get clusters)
        }
    }
    let plain = (flow_graph_of $state $family "" ($tree | get own))
    let nodes = ($plain | get nodes)
    if ($nodes | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no nodes declared" }
    }
    let labelled = (flow_labelled false $nodes ($plain | get named) ($plain | get shaped) ($plain | get barred))
    {dir: $dir, state: false, nodes: $labelled, edges: ($plain | get edges)}
}
