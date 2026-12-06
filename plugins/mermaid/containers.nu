# The container pass: the `subgraph` headers a block nests, the tree they pair
# into, the id rules every level obeys, and the nested graph records the band
# layout draws. The statement grammar itself lives in grammar.nu.
use grammar.nu *

# One container header: its id and the title a bracket names (quotes stripped),
# or `null` for a statement that opens no container.
def flow_container_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^subgraph\s+(?<id>[A-Za-z0-9_.\-]+)(?:\s*\[(?<title>[^\]]*)\])?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let id = ($parsed.0 | get id)
    let raw = ($parsed.0 | get -o title | default "" | str trim)
    let quoted = (
        ($raw | str length) > 1
        and ($raw | str starts-with '"')
        and ($raw | str ends-with '"')
    )
    let title = (if $quoted { $raw | str substring 1..<(($raw | str length) - 1) } else { $raw })
    {id: $id, title: $title}
}

# Whether a statement is a styling line the family accepts and ignores.
def flow_style_of [statement: string] {
    ($statement | str starts-with "style ") or ($statement | str starts-with "classDef ")
}

# The direction a `direction` line names, or `null` for any other statement. An
# argument outside the four names is not a direction line: it reads as a plain
# statement and is unaccepted.
def flow_direction_of [statement: string] {
    let parsed = ($statement | parse --regex '^direction\s+(?<dir>\S+)$' | to json --raw | from json)
    if ($parsed | is-empty) { return null }
    let dir = ($parsed.0 | get dir | str uppercase)
    if not ($dir in $FLOW_DIRECTIONS) { return null }
    $dir
}

# The statements of a block as a tree of scopes: the root's own statements and
# its nested containers. A flowchart pairs a `subgraph` header with `end`; a state
# diagram pairs a `state <id> {` header with `}`. The styling lines and the
# `direction` keyword are the flowchart's own and stay its own. `null` answers a
# block whose container grammar is not well formed (a close token with no open
# container, an unclosed container, a `direction` line outside a container, an
# unknown `direction` argument).
def flow_tree_read [state: bool, statements: list, at: int, inner: bool] {
    let total = ($statements | length)
    mut own = []
    mut children = []
    mut dir = ""
    mut index = $at
    while $index < $total {
        let statement = ($statements | get $index)
        let head = (
            if $state { flow_composite_of $statement } else { flow_container_of $statement }
        )
        if $head != null {
            let sub = (flow_tree_read $state $statements ($index + 1) true)
            if ($sub == null) { return null }
            $children = (
                $children
                | append {
                    id: ($head | get id)
                    title: (if $state { "" } else { $head | get title })
                    at: $index
                    dir: ($sub | get dir)
                    own: ($sub | get own)
                    children: ($sub | get children)
                }
            )
            $index = ($sub | get next)
            continue
        }
        let shut = (if $state { flow_composite_end $statement } else { $statement == "end" })
        if $shut {
            if not $inner { return null }
            return {own: $own, children: $children, dir: $dir, next: ($index + 1)}
        }
        if not $state {
            if (flow_style_of $statement) {
                $index = $index + 1
                continue
            }
            let named = (flow_direction_of $statement)
            if $named != null {
                if not $inner { return null }
                $dir = $named
                $index = $index + 1
                continue
            }
            if ($statement | str starts-with "direction ") { return null }
        }
        $own = ($own | append {text: $statement, at: $index})
        $index = $index + 1
    }
    if $inner { return null }
    {own: $own, children: $children, dir: $dir, next: $index}
}

# Every container id a tree opens, at any depth.
def flow_tree_ids [tree: record] {
    mut out = []
    for child in ($tree | get children) {
        $out = ($out | append ($child | get id))
        $out = ($out | append (flow_tree_ids $child))
    }
    $out
}

# Every scope key a container's subtree holds: its own id and its descendants'.
def flow_scope_keys [node: record] {
    mut out = [($node | get id)]
    for child in ($node | get -o children | default []) {
        $out = ($out | append (flow_scope_keys $child))
    }
    $out
}

# Every id a tree declares as a bare node, at any depth.
def flow_tree_bare [tree: record] {
    mut out = []
    for entry in ($tree | get own) {
        let statement = ($entry | get text)
        if ($statement | str contains "-") { continue }
        let node = (flow_endpoint_of $statement)
        if $node == null { continue }
        $out = ($out | append $node.id)
    }
    for child in ($tree | get children) {
        $out = ($out | append (flow_tree_bare $child))
    }
    $out
}

# The statement tree of a block, with the id rules checked: no container id may
# open twice, and no container id may also be declared a member.
export def flow_tree_of [state: bool, statements: list] {
    let tree = (flow_tree_read $state $statements 0 false)
    if ($tree == null) { return null }
    let ids = (flow_tree_ids $tree)
    if (($ids | length) != (($ids | uniq) | length)) { return null }
    let bare = (flow_tree_bare $tree)
    for id in $ids {
        if $id in $bare { return null }
    }
    {own: ($tree | get own), children: ($tree | get children)}
}

# Every node id a container record holds, at any depth.
def flow_deep_names [cluster: record] {
    mut out = []
    for node in ($cluster | get nodes) {
        $out = ($out | append ($node | get name))
    }
    for child in ($cluster | get -o clusters | default []) {
        $out = ($out | append ($child | get id))
        $out = ($out | append (flow_deep_names $child))
    }
    $out
}

# The ids a statement names: the endpoints of its edges, or the node it declares.
# The statement is prepared the way the graph reader prepares it, so the ids a
# state diagram's `[*]` markers and colon labels claim are the ids the picture
# draws.
def flow_ids_of [state: bool, scope: string, statement: string] {
    let prepared = (flow_prepared_of $state $scope $statement)
    if ($prepared == null) { return [] }
    let text = ($prepared | get text)
    let pairs = (flow_edges_of $text)
    let pairs = (if $pairs == null { null } else { $pairs | to json --raw | from json })
    if ($pairs != null) {
        mut out = []
        for pair in $pairs {
            $out = ($out | append ($pair | get from | into string))
            $out = ($out | append ($pair | get to | into string))
        }
        return $out
    }
    let node = (flow_endpoint_of $text)
    if $node == null { return [] }
    [($node | get id)]
}

# Every claim a tree makes on an id: the scope that names it, and the order of
# the statement that names it. A container header claims its own id for the scope
# that holds the header, so a container id is never claimable as a member by an
# edge endpoint, whichever statement names it first.
def flow_claims_of [state: bool, tree: record, key: string, containers: list] {
    mut out = []
    for entry in ($tree | get own) {
        for id in (flow_ids_of $state $key ($entry | get text)) {
            if $id in $containers { continue }
            $out = ($out | append {at: ($entry | get at), id: $id, key: $key})
        }
    }
    for child in ($tree | get children) {
        $out = ($out | append {at: ($child | get at), id: ($child | get id), key: $key})
        $out = ($out | append (flow_claims_of $state $child ($child | get id) $containers))
    }
    $out
}

# The scope each id belongs to: the scope whose statement names it first in the
# block, and the scope holding the header for a container id. An id a container
# names first is a member of that container even when an enclosing scope names it
# too; the later mention is a boundary-edge endpoint.
export def flow_owners_of [state: bool, tree: record] {
    let containers = (flow_tree_ids $tree)
    let claims = (flow_claims_of $state $tree "" $containers | sort-by at)
    mut owners = {}
    for claim in $claims {
        let id = ($claim | get id)
        if ($owners | get -o $id) == null {
            $owners = ($owners | upsert $id ($claim | get key))
        }
    }
    $owners
}

# One scope's graph: the ids it owns (first mention wins, see `flow_owners_of`)
# plus its child containers, whose ids enter the node set as super-nodes. An
# edge that names an id an enclosing scope owns leaves the scope with its `up`
# edges; an edge that names an id a child owns anchors at that child's wall; an
# edge whose two ends one child scope owns is handed down and drawn inside that
# wall; an edge whose two ends belong to other scopes is spilled up until it
# reaches the deepest scope holding both ends, where it anchors at the walls it
# crosses. The dialect is the one the block declared: a state scope reads its
# statements with the state grammar, its `[*]` markers named for the scope that
# declares them. `null` answers a scope whose statements are not a graph this
# renderer accepts.
export def flow_group_of [state: bool, dir: string, group: record, inner: bool, key: string, owners: record, restated: list] {
    let texts = ($group | get own | each { |entry| $entry | get text })
    let plain = (flow_graph_of $state $key $texts)
    if ($plain == null) { return null }
    let plain_frozen = ($plain | to json --raw | from json)
    let owners_frozen = ($owners | to json --raw | from json)
    let carried = ($restated | to json --raw | from json)
    # Every scope a child owns, and the edges whose two ends belong to one of
    # them. A member-to-member edge restated outside its wall belongs inside, so
    # each such edge is handed down to the child that owns both of its ends.
    let scopes = (
        $group | get children | each { |child|
            {id: ($child | get id), keys: (flow_scope_keys $child)}
        }
    )
    let below = ($scopes | each { |scope| $scope | get keys } | flatten)
    mut hand = {}
    for scope in $scopes {
        let mine = (
            ($plain_frozen | get edges | append $carried) | where { |edge|
                let of = ($owners_frozen | get -o ($edge | get from) | default $key)
                let ot = ($owners_frozen | get -o ($edge | get to) | default $key)
                ($of == $ot) and ($of in ($scope | get keys))
            }
        )
        $hand = ($hand | upsert ($scope | get id) $mine)
    }
    mut clusters = []
    mut ups = []
    for child in ($group | get children) {
        let child_dir = (if ($child | get dir) == "" { $dir } else { $child | get dir })
        let sub = (
            flow_group_of $state $child_dir {own: ($child | get own), children: ($child | get children)} true (
                $child | get id
            ) $owners ($hand | get -o ($child | get id) | default [])
        )
        if ($sub == null) { return null }
        $clusters = (
            $clusters
            | append {
                id: ($child | get id)
                title: (if ($child | get title) == "" { $child | get id } else { $child | get title })
                dir: $child_dir
                state: $state
                nodes: ($sub | get nodes)
                edges: ($sub | get edges)
                clusters: ($sub | get clusters)
            }
        )
        $ups = ($ups | append ($sub | get up))
    }
    # An edge a child spilled whose two ends one deeper scope holds belongs inside
    # that scope's wall: it joins that cluster's edges instead of lifting here, so
    # a restatement out of one sibling still draws where its endpoints live.
    let spilled = ($ups | flatten | to json --raw | from json)
    mut carried_up = []
    mut echo = []
    for edge in $spilled {
        let of = ($owners_frozen | get -o ($edge | get from) | default $key)
        let ot = ($owners_frozen | get -o ($edge | get to) | default $key)
        if $of == $ot and $of != $key and ($of in $below) {
            $clusters = (
                $clusters | each { |cluster|
                    if ($cluster | get id) == $of {
                        $cluster | upsert edges (
                            ($cluster | get edges) | append {
                                from: ($edge | get from)
                                to: ($edge | get to)
                                label: ($edge | get label)
                            }
                        )
                    } else {
                        $cluster
                    }
                }
            )
            continue
        }
        $carried_up = ($carried_up | append $edge)
        # An edge this scope owns is drawn in its card here: it is spent, so it
        # is not echoed on, where an enclosing scope would append it a second
        # time. Everything else keeps travelling to the scope that holds it.
        if not (($of == $key) and ($ot == $key)) {
            $echo = ($echo | append $edge)
        }
    }
    mut holder = {}
    for cluster in $clusters {
        for name in (flow_deep_names $cluster) {
            $holder = ($holder | upsert $name ($cluster | get id))
        }
    }
    let lift = ($holder | to json --raw | from json)
    mut internal = []
    mut spill = []
    for edge in ($plain_frozen | get edges) {
        let of = ($owners_frozen | get -o ($edge | get from) | default $key)
        let ot = ($owners_frozen | get -o ($edge | get to) | default $key)
        # The edge's two ends are one child scope's: it is drawn inside that
        # wall, so it neither lifts to a self-edge here nor spills outward.
        if $of == $ot and ($of in $below) { continue }
        # An end this scope does not own and no child holds belongs to another
        # scope: the edge leaves this card and lives at the deepest scope holding
        # both ends, where it anchors at the walls it crosses.
        let outside = (
            (($of != $key) and not ($of in $below))
            or (($ot != $key) and not ($ot in $below))
        )
        if $outside {
            $spill = ($spill | append $edge)
        } else {
            $internal = ($internal | append $edge)
        }
    }
    # A restated edge this scope owns is internal here; one a deeper scope owns
    # was already handed further down the tree and is not drawn at this level.
    let kept = (
        $carried | where { |edge|
            let of = ($owners_frozen | get -o ($edge | get from) | default $key)
            let ot = ($owners_frozen | get -o ($edge | get to) | default $key)
            ($of == $key) and ($ot == $key)
        }
    )
    let spread = ($internal | append $carried_up | append ($kept))
    let spread_frozen = ($spread | to json --raw | from json)
    let edges = (
        $spread_frozen
        | each { |edge|
            {
                from: ($lift | get -o ($edge | get from) | default ($edge | get from))
                to: ($lift | get -o ($edge | get to) | default ($edge | get to))
                label: ($edge | get label)
            }
        }
    )
    let up = (
        if $inner {
            let carry = ($spill | to json --raw | from json)
            $carry | append $echo
        } else {
            []
        }
    )
    mut names = (
        $plain_frozen
        | get nodes
        | where { |name| ($owners_frozen | get -o $name | default $key) == $key }
    )
    for cluster in $clusters {
        let id = ($cluster | get id)
        if not ($id in $names) { $names = ($names | append $id) }
    }
    if ($names | is-empty) {
        if $inner { return {nodes: [], edges: [], clusters: [], up: $up} }
        return null
    }
    let named = ($plain | get named)
    let frozen = ($clusters | to json --raw | from json)
    # The labels this scope's own nodes carry, read the way the family's flat pass
    # reads them: a state diagram's markers show their glyphs.
    mut shown_of = {}
    for node in (flow_labelled $state ($plain_frozen | get nodes) $named) {
        $shown_of = ($shown_of | upsert ($node | get name) ($node | get label))
    }
    let shown_of = ($shown_of | to json --raw | from json)
    let labelled = (
        $names
        | each { |name|
            let cluster = ($frozen | where { |one| ($one | get id) == $name })
            let shown = (
                if ($cluster | is-empty) {
                    $shown_of | get -o $name | default $name
                } else {
                    $cluster | first | get title
                }
            )
            {name: $name, label: $shown}
        }
    )
    {nodes: $labelled, edges: $edges, clusters: $clusters, up: $up}
}
