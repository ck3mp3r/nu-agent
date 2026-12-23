use ../endpoints.nu *
use declared.nu *
use edges.nu *
use state.nu *

# One statement prepared for the graph reader: the text its endpoints are read
# from — a state diagram's colon label split off, then its `[*]` markers named in
# `scope` — the label that split found, and whether it found one. A state
# statement that declares its node in words answers the node itself in `declared`,
# with the text its id, so the graph reader meets it as a node rather than an edge;
# one that annotates a state answers the note itself, declaring no node. `null`
# answers a statement the dialect does not accept.
export def flow_prepared_of [state: bool, scope: string, statement: string] {
    # The `--` concurrency separator splits a scope into parallel regions this
    # renderer does not draw; the statement is unaccepted, so the block rejects.
    if $state and $statement == "--" { return null }
    let note = (if $state { flow_note_of $statement } else { null })
    if $note != null {
        return {text: "", label: "", split: false, declared: null, note: $note}
    }
    let declared = (if $state { flow_declared_of $statement } else { null })
    if $declared != null {
        return {text: ($declared | get id), label: "", split: false, declared: $declared}
    }
    let split = (if $state { flow_label_split $state $scope $statement } else { null })
    let text = (if $split == null { $statement } else { $split.edges })
    let marked = (flow_mark_state $state $scope $text)
    if ($marked == null) { return null }
    {
        text: $marked
        label: (if $split == null { "" } else { $split.label })
        split: ($split != null)
        declared: null
    }
}

# The statements of one scope as a plain graph: the ids it names in first-seen
# order, the labels they carry, the shape each id's bracket draws, the bar an
# annotation declares for an id, its edges, and the notes the block attaches to its
# states — absent for a block that carries none, so a card without notes reads the
# record it always read. A statement this renderer does not accept throws, carrying
# the statement, the physical line that wrote it, and the family the block declared.
export def flow_graph_of [state: bool, family: string, scope: string, entries: list] {
    mut nodes = []
    mut named = {}
    mut shaped = {}
    mut barred = {}
    mut notes = []
    mut edges = []
    for entry in $entries {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        # A state diagram reads a transition label as the text after the colon its
        # statement trails. The split comes before the `[*]` markers are named, so
        # a label that follows one still leaves the endpoint where the marker reads
        # it. A statement that declares its node in words names no edge, so it
        # reads as that node and the label it declares, and a note hangs off the
        # node it annotates without naming one of its own.
        let prepared = (flow_prepared_of $state $scope $statement)
        if ($prepared == null) {
            error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
        }
        let note = ($prepared | get -o note)
        if $note != null {
            $notes = ($notes | append $note)
            continue
        }
        let marked = ($prepared | get text)
        let declared = ($prepared | get -o declared)
        let read = (if $declared == null { flow_edges_of $marked $state } else { null })
        let pairs = (if $read == null { null } else { $read | to json --raw | from json })
        if ($pairs != null) {
            for pair in $pairs {
                let from = ($pair | get from | into string)
                let to = ($pair | get to | into string)
                if (not $state) and $from == $to {
                    error make { msg: $"  line ($line): ($statement)\n  why: the edge connects ($from) to itself" }
                }
                let label = (
                    if ($prepared | get split) {
                        $prepared | get label
                    } else {
                        $pair | get label | into string
                    }
                )
                let from_label = ($pair | get from_label | into string)
                let to_label = ($pair | get to_label | into string)
                # The shape rides the node records the same way the label does: a
                # mention that names no bracket keeps the shape the block gave the
                # id, so a bare `A` draws the box `A([text])` declared.
                let from_shape = ($pair | get -o from_shape | default "")
                let to_shape = ($pair | get -o to_shape | default "")
                for name in [$from $to] {
                    if not ($name in $nodes) {
                        $nodes = ($nodes | append $name)
                    }
                }
                if $from_label != "" { $named = ($named | upsert $from $from_label) }
                if $to_label != "" { $named = ($named | upsert $to $to_label) }
                if $from_shape != "" { $shaped = ($shaped | upsert $from $from_shape) }
                if $to_shape != "" { $shaped = ($shaped | upsert $to $to_shape) }
                $edges = (
                    $edges
                    | append {
                        from: $from
                        to: $to
                        label: $label
                        dashed: ($pair | get -o dashed | default false)
                        thick: ($pair | get -o thick | default false)
                        from_end: ($pair | get -o from_end | default "none")
                        to_end: ($pair | get -o to_end | default "arrow")
                    }
                )
            }
        } else {
            # A bare declaration names one node, and in a flowchart a `&` list of
            # them: every member is a node of its own.
            let declared_nodes = (if $declared == null { flow_nodes_of $state $marked } else { [$declared] })
            if $declared_nodes == null or ($declared_nodes | is-empty) {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            for node in $declared_nodes {
                if not ($nodes | any { |seen| $seen == $node.id }) {
                    $nodes = ($nodes | append $node.id)
                }
                if $node.label != "" { $named = ($named | upsert $node.id $node.label) }
                let node_shape = ($node | get -o shape | default "")
                if $node_shape != "" { $shaped = ($shaped | upsert $node.id $node_shape) }
                let node_bar = ($node | get -o bar | default "")
                if $node_bar != "" { $barred = ($barred | upsert $node.id $node_bar) }
            }
        }
    }
    let nodes = $nodes
    let named = $named
    let shaped = $shaped
    let barred = $barred
    let notes = ($notes | to json --raw | from json)
    let edges = ($edges | to json --raw | from json)
    flow_noted {nodes: $nodes, named: $named, shaped: $shaped, barred: $barred, edges: $edges} $notes
}

# A graph record carrying its notes, or the record alone when the block carried
# none: the empty case stays out of the data, so a card without notes is the
# record it always was and no drawer has to read an empty list.
export def flow_noted [graph: record, notes: list] {
    if ($notes | is-empty) { return $graph }
    $graph | upsert notes $notes
}

# The labels, shapes and bars a graph's nodes carry: the name a bracket gave, the
# pseudo-state glyphs a state diagram shows, or the id itself, beside the shape the
# id's bracket draws — empty for a node no bracket shaped, which the drawers read as
# the square box — and the bar an annotation declared for it, empty for every node
# that draws a box.
export def flow_labelled [state: bool, nodes: list, named: record, shaped: record, barred: record] {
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
        {
            name: $name
            label: $shown
            shape: ($shaped | get -o $name | default "")
            bar: ($barred | get -o $name | default "")
        }
    }
}
