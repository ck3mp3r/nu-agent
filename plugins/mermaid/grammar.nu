# ─── flowchart family ─────────────────────────────────────────────────────────

# The directions a flowchart header may name. A header that omits one flows top
# to bottom, which is mermaid's own default.
export const FLOW_DIRECTIONS = ["LR" "RL" "TB" "BT"]

# The statements of a block: one per line, each line split on `;`, trimmed, the
# empty ones dropped. Every family reads a block through this.
export def statements_of [content: string] {
    $content
    | lines
    | each { |line| $line | split row ";" }
    | flatten
    | each { |statement| $statement | str trim }
    | where { |statement| $statement != "" }
}

# The two glyphs a state diagram's `[*]` names: the initial pseudo-state and the
# final one. Any other `[*]` outside a state diagram is unaccepted syntax.
const STATE_START = "●"
const STATE_FINAL = "◉"

# One end of an edge: its id, and the label a bracket, paren or brace names.
# `null` answers text that is not an endpoint.
export def flow_endpoint_of [text: string] {
    let parsed = (
        $text
        | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)(?:\[(?<square>[^\]]*)\]|\((?<round>[^)]*)\)|\{(?<braced>[^}]*)\})?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let square = ($parsed.0 | get -o square | default "")
    let round = ($parsed.0 | get -o round | default "")
    let braced = ($parsed.0 | get -o braced | default "")
    let id = ($parsed.0 | get id)
    let label = (if $square != "" { $square } else if $round != "" { $round } else { $braced })
    {id: $id, label: $label}
}

# The edges one statement declares, as its adjacent pairs, plus the labels the
# endpoints name inline. `null` answers a statement that declares no edge.
#
# Three arrow forms are accepted — `-->`, `---`, `--` — and a chain splits into
# its adjacent pairs. A labelled edge keeps its text: `A -->|t| B` and
# `A -- t --> B` both answer one pair carrying `t`.
export def flow_edges_of [statement: string] {
    let labelled = (
        $statement
        | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*-{2,}>\s*\|(?<label>[^|]*)\|\s*(?<b>[A-Za-z0-9_.\-]+(?:\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
        | to json --raw
        | from json
    )
    if (not ($labelled | is-empty)) {
        let a = ($labelled.0 | get a)
        let b = ($labelled.0 | get b)
        let label = ($labelled.0 | get label)
        return (flow_pair_of $a $b $label)
    }
    let dashed = (
        $statement
        | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*--\s+(?<label>[^-|]+?)\s*-{2,}>\s*(?<b>[A-Za-z0-9_.\-]+(?:\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
        | to json --raw
        | from json
    )
    if (not ($dashed | is-empty)) {
        let a = ($dashed.0 | get a)
        let b = ($dashed.0 | get b)
        let label = ($dashed.0 | get label)
        return (flow_pair_of $a $b $label)
    }
    flow_chain_of $statement
}

# The adjacent pairs of a statement read as a plain chain of endpoints: the pairs
# themselves, and the labels their endpoints name inline. `null` answers a
# statement with no arrow, or one whose text is not a chain of endpoints alone.
def flow_chain_of [statement: string] {
    if ($statement !~ '-{2,}') { return null }
    let texts = (
        $statement
        | str replace --all --regex '\s*-{2,}>?\s*' "\u{1}"
        | split row "\u{1}"
        | each { |text| $text | str trim }
    )
    mut ends = []
    for text in $texts {
        if $text == "" { return null }
        let end = (flow_endpoint_of $text)
        if ($end == null) { return null }
        $ends = ($ends | append $end)
    }
    mut pairs = []
    let last = (($ends | length) - 1)
    for index in 0..<$last {
        let from = ($ends | get $index)
        let to = ($ends | get ($index + 1))
        $pairs = (
            $pairs
            | append {
                from: $from.id
                to: $to.id
                label: ""
                from_label: $from.label
                to_label: $to.label
            }
        )
    }
    $pairs
}

# The statement split at the first colon that trails a chain of endpoints: the
# edge text before it, and the transition label after it, trimmed. `null` answers
# a statement with no such colon, and also one whose edge text names a chain of
# more than one transition or carries a flowchart label form: neither has a single
# transition to hang the text on, so the statement stays unaccepted.
def flow_label_split [state: bool, scope: string, statement: string] {
    if not ($statement | str contains ":") { return null }
    let texts = ($statement | split row ":")
    let last = (($texts | length) - 1)
    for index in 0..<$last {
        let edges = (($texts | take ($index + 1)) | str join ":" | str trim)
        let label = (($texts | skip ($index + 1)) | str join ":" | str trim)
        let marked = (flow_mark_state $state $scope $edges)
        if ($marked == null) { continue }
        let pairs = (flow_chain_of $marked)
        if ($pairs == null) { continue }
        if ($pairs | length) != 1 { return null }
        return {edges: $edges, label: $label}
    }
    null
}

# One labelled edge, as the pair record the caller reads.
def flow_pair_of [a: string, b: string, label: string] {
    let from = (flow_endpoint_of $a)
    let to = (flow_endpoint_of $b)
    if ($from == null) or ($to == null) { return null }
    [[from to label from_label to_label]; [$from.id $to.id $label $from.label $to.label]]
}

# One statement prepared for the graph reader: the text its endpoints are read
# from — a state diagram's colon label split off, then its `[*]` markers named in
# `scope` — the label that split found, and whether it found one. `null` answers a
# statement the dialect does not accept.
export def flow_prepared_of [state: bool, scope: string, statement: string] {
    # The `--` concurrency separator splits a scope into parallel regions this
    # renderer does not draw; the statement is unaccepted, so the block rejects.
    if $state and $statement == "--" { return null }
    let split = (if $state { flow_label_split $state $scope $statement } else { null })
    let text = (if $split == null { $statement } else { $split.edges })
    let marked = (flow_mark_state $state $scope $text)
    if ($marked == null) { return null }
    {
        text: $marked
        label: (if $split == null { "" } else { $split.label })
        split: ($split != null)
    }
}

# The statements of one scope as a plain graph: the ids it names in first-seen
# order, the labels they carry, and its edges. `null` answers a statement this
# renderer does not accept.
export def flow_graph_of [state: bool, scope: string, statements: list] {
    mut nodes = []
    mut named = {}
    mut edges = []
    for statement in $statements {
        # A state diagram reads a transition label as the text after the colon its
        # statement trails. The split comes before the `[*]` markers are named, so
        # a label that follows one still leaves the endpoint where the marker reads
        # it.
        let prepared = (flow_prepared_of $state $scope $statement)
        if ($prepared == null) { return null }
        let marked = ($prepared | get text)
        let pairs = (flow_edges_of $marked)
        let pairs = (if $pairs == null { null } else { $pairs | to json --raw | from json })
        if ($pairs != null) {
            for pair in $pairs {
                let from = ($pair | get from | into string)
                let to = ($pair | get to | into string)
                let label = (
                    if ($prepared | get split) {
                        $prepared | get label
                    } else {
                        $pair | get label | into string
                    }
                )
                let from_label = ($pair | get from_label | into string)
                let to_label = ($pair | get to_label | into string)
                for name in [$from $to] {
                    if not ($name in $nodes) {
                        $nodes = ($nodes | append $name)
                    }
                }
                if $from_label != "" { $named = ($named | upsert $from $from_label) }
                if $to_label != "" { $named = ($named | upsert $to $to_label) }
                $edges = ($edges | append {from: $from, to: $to, label: $label})
            }
        } else {
            let node = (flow_endpoint_of $marked)
            if ($node == null) { return null }
            if not ($nodes | any { |seen| $seen == $node.id }) {
                $nodes = ($nodes | append $node.id)
            }
            if $node.label != "" { $named = ($named | upsert $node.id $node.label) }
        }
    }
    let nodes = $nodes
    let named = $named
    let edges = ($edges | to json --raw | from json)
    {nodes: $nodes, named: $named, edges: $edges}
}

# The labels a graph's nodes carry: the name a bracket gave, the pseudo-state
# glyphs a state diagram shows, or the id itself.
export def flow_labelled [state: bool, nodes: list, named: record] {
    $nodes
    | each { |name|
        let label = ($named | get -o $name | default "")
        let pseudo = (flow_pseudo_kind $name)
        let shown = (
            if $label != "" {
                $label
            } else if $state and $pseudo == "__start" {
                $STATE_START
            } else if $state and $pseudo == "__final" {
                $STATE_FINAL
            } else {
                $name
            }
        )
        {name: $name, label: $shown}
    }
}

# The `[*]` marker a node id names, or `""` for an id that names none. A marker
# inside a composite carries that composite's id as its prefix, so an inner start
# is never the start its enclosing scope declared.
def flow_pseudo_kind [name: string] {
    if $name == "__start" or ($name | str ends-with ".__start") {
        "__start"
    } else if $name == "__final" or ($name | str ends-with ".__final") {
        "__final"
    } else {
        ""
    }
}

# The id `scope` gives a `[*]` marker: the root scope names it plainly, and a
# composite prefixes it with its own id.
def flow_pseudo_id [scope: string, which: string] {
    if $scope == "" { $which } else { $"($scope).($which)" }
}

# The statement with its `[*]` pseudo-states named in `scope`, or `null` when it
# carries one a state diagram is the only dialect that may.
export def flow_mark_state [state: bool, scope: string, statement: string] {
    if $state {
        let start = (flow_pseudo_id $scope "__start")
        let final = (flow_pseudo_id $scope "__final")
        if $statement == "[*]" {
            $start
        } else if ($statement | str starts-with "[*]") {
            $statement | str replace --all "[*]" $start
        } else if ($statement | str ends-with "[*]") {
            $statement | str replace --all "[*]" $final
        } else if ($statement | str contains "[*]") {
            null
        } else {
            $statement
        }
    } else if ($statement | str contains "[*]") {
        null
    } else {
        $statement
    }
}

# A composite state's opening token: the id `state <id> {` declares, or `null` for
# a statement that opens no composite scope.
export def flow_composite_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^state\s+(?<id>[A-Za-z0-9_.\-]+)\s*\{$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {id: ($parsed.0 | get id)}
}

# Whether a statement is the close token of a composite scope.
export def flow_composite_end [statement: string] {
    $statement == "}"
}
