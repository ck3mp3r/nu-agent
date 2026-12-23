# The class family: class boxes carrying member rows, the relation separators with
# their end glyphs, cardinalities folded into the edge label, and the two note forms.
# The parser answers the flowchart's own graph record shape, so the card draws through
# the landed layered walk with the multi-row box painter.
use core.nu *
use grammar *
use ladder.nu [flow_cluster_cards flow_line_fit]
use rows-tb *

# The relation separators, each with the ends and the line style it names, and the
# pattern its token reads by. The two diamond forms carry their glyph at both ends.
# The longer tokens stand first so a run that starts one of them reads as that form.
const CLASS_SEPARATORS = [
    {token: "<|--", rx: '<\|--', from: "triangle-open", to: "none", dashed: false}
    {token: "--|>", rx: '--\|>', from: "none", to: "triangle-open", dashed: false}
    {token: "*--", rx: '\*--', from: "diamond-fill", to: "diamond-fill", dashed: false}
    {token: "--*", rx: '--\*', from: "diamond-fill", to: "diamond-fill", dashed: false}
    {token: "o--", rx: 'o--', from: "diamond-open", to: "diamond-open", dashed: false}
    {token: "--o", rx: '--o', from: "diamond-open", to: "diamond-open", dashed: false}
    {token: "<..", rx: '<\.\.', from: "arrow", to: "none", dashed: true}
    {token: "..>", rx: '\.\.>', from: "none", to: "arrow", dashed: true}
    {token: "<--", rx: '<--', from: "arrow", to: "none", dashed: false}
    {token: "-->", rx: '-->', from: "none", to: "arrow", dashed: false}
    {token: "..", rx: '\.\.', from: "none", to: "none", dashed: true}
    {token: "--", rx: '--', from: "none", to: "none", dashed: false}
]

# A label as the card shows it: trimmed, and the quotes a quoted label wraps stripped,
# which is the rule a container title reads by.
def class_label [text: string] {
    let written = ($text | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    if $quoted { $written | str substring 1..<(($written | str length) - 1) } else { $written }
}

# Where a class box stands in the node list, or `null` for one no statement declared.
def class_index_of [nodes: list, id: string] {
    let held = ($nodes | enumerate | where { |one| ($one | get item | get name) == $id })
    if ($held | is-empty) { return null }
    $held | first | get index
}

# The node list with a class box declared: a new box carries the label its bracket
# names, or its id when it names none, and the namespace scope it stands in; a box
# already standing takes a label a later declaration gives it and keeps its rows.
def class_declare [nodes: list, id: string, label: string, scope: string] {
    let at = (class_index_of $nodes $id)
    if $at == null {
        let shown = (if $label == "" { $id } else { $label })
        return ($nodes | append {name: $id, label: $shown, shape: "", bar: "", rows: [], scope: $scope})
    }
    if $label == "" { return $nodes }
    $nodes | update $at { |one| $one | upsert label $label }
}

# The node list with one member row appended to a class box, the box declared first
# when no statement named it yet.
def class_add_row [nodes: list, id: string, text: string, scope: string] {
    let base = (class_declare $nodes $id "" $scope)
    let at = (class_index_of $base $id)
    $base | update $at { |one| $one | upsert rows (($one | get rows) | append {kind: "text", text: $text}) }
}

# The namespace a statement opens: its id, or `null` for a statement that opens none.
def class_namespace_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^namespace\s+(?<id>[A-Za-z0-9_.\-]+)\s*\{$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {id: ($parsed.0 | get id)}
}

# The class box a statement declares: its id, the label its bracket names, and whether
# the statement opens a body the following lines fill.
def class_box_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^class\s+(?<id>[A-Za-z0-9_.\-~]+)(?:\[(?<label>[^\]]*)\])?\s*(?<open>\{)?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {
        id: ($parsed.0 | get id)
        label: (class_label ($parsed.0 | get -o label | default ""))
        open: (($parsed.0 | get -o open | default "") != "")
    }
}

# One `Foo : member` line: the class it appends to and the row text as written.
def class_member_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<id>[A-Za-z0-9_.\-~]+)\s*:\s*(?<text>.+)$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let text = ($parsed.0 | get text | str trim)
    if $text == "" { return null }
    {id: ($parsed.0 | get id), text: $text}
}

# A note: `note for <id> "text"` attaches to a class box, and a floating `note
# "text"` names no box, so the notes split hands it to the card's foot.
def class_note_of [statement: string] {
    let attached = (
        $statement
        | parse --regex '^note\s+for\s+(?<id>[A-Za-z0-9_.\-]+)\s+"(?<text>[^"]*)"$'
        | to json --raw
        | from json
    )
    if not ($attached | is-empty) {
        let text = ($attached.0 | get text | str trim)
        if $text != "" { return {state: ($attached.0 | get id), text: $text} }
    }
    let floating = (
        $statement
        | parse --regex '^note\s+"(?<text>[^"]*)"$'
        | to json --raw
        | from json
    )
    if not ($floating | is-empty) {
        let text = ($floating.0 | get text | str trim)
        if $text != "" { return {state: "", text: $text} }
    }
    null
}

# One side of a relation: the class it names and the cardinality string written beside
# it, before the id or after it.
def class_side_of [text: string] {
    let parsed = (
        $text
        | str trim
        | parse --regex '^(?:"(?<before>[^"]*)"\s+)?(?<id>[A-Za-z0-9_.\-~]+)(?:\s+"(?<after>[^"]*)")?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let before = ($parsed.0 | get -o before)
    let after = ($parsed.0 | get -o after)
    {
        id: ($parsed.0 | get id)
        card: (if $before != null { $before } else if $after != null { $after } else { "" })
    }
}

# The edge a relation statement declares: its two boxes, the ends and the line style
# its separator names, and the label its cardinalities fold into — the two strings
# joined by `·`, with a written label appended after the fold. `null` answers a
# statement that is no relation.
def class_relation_of [statement: string] {
    let tokens = ($CLASS_SEPARATORS | each { |one| $one | get rx } | str join "|")
    let split = ($statement | parse --regex '^(?<head>.+?)\s*:\s*(?<label>.+)$' | to json --raw | from json)
    let head = (if ($split | is-empty) { $statement } else { $split.0 | get head })
    let written = (if ($split | is-empty) { "" } else { $split.0 | get label | str trim })
    let matched = (
        $head
        | parse --regex ('^(?<left>.+?)\s*(?<sep>(' + $tokens + '))\s*(?<right>.+?)$')
        | to json --raw
        | from json
    )
    if ($matched | is-empty) { return null }
    let sep = ($matched.0 | get sep)
    let held = ($CLASS_SEPARATORS | where { |one| ($one | get token) == $sep } | first)
    let left = (class_side_of ($matched.0 | get left))
    let right = (class_side_of ($matched.0 | get right))
    if $left == null or $right == null { return null }
    let cards = ([($left | get card) ($right | get card)] | where { |one| $one != "" })
    let fold = ($cards | str join " · ")
    let label = (
        if $fold == "" { $written } else if $written == "" { $fold } else { $fold + " " + $written }
    )
    {
        from: ($left | get id)
        to: ($right | get id)
        label: $label
        dashed: ($held | get dashed)
        from_end: ($held | get from)
        to_end: ($held | get to)
    }
}

# The chain of namespace ids a class stands in: its scope split into the ids each level
# names, and nothing for a class the block draws at the root.
def class_chain_of [name: string, nodes: list] {
    let held = ($nodes | where { |one| ($one | get name) == $name } | first)
    if ($held | is-empty) { return null }
    let scope = ($held | get scope)
    if $scope == "" { return [] }
    $scope | split row "/"
}

# How deep the scope two chains share reaches: the count of leading namespace ids they
# have in common.
def class_shared_depth [one: list, two: list] {
    let most = ([($one | length) ($two | length)] | math min)
    mut at = 0
    while $at < $most {
        if ($one | get $at) != ($two | get $at) { break }
        $at = $at + 1
    }
    $at
}

# The id one relation end carries at a scope: the node's own id where its scope is that
# scope, and the child namespace's id where the node stands below it.
def class_lifted [name: string, chain: list, depth: int] {
    if ($chain | length) == $depth { return $name }
    $chain | get $depth
}

# One scope's record: its own class boxes, then the namespaces it holds in declaration
# order, the edges and the notes it owns, and the records of the namespaces nested in
# it. A scope carrying no note leaves the field out, so a block without one reads as it
# always did.
def class_scope_of [key: string, spaces: list, nodes: list, edges: list, notes: list] {
    let own = (
        $nodes
        | where { |one| ($one | get scope) == $key }
        | each { |one| $one | reject scope }
    )
    let kids = (
        $spaces
        | where { |one| ((($one | get path) | take ((($one | get path) | length) - 1)) | str join "/") == $key }
    )
    let shown = (
        $own
        | append (
            $kids | each { |one|
                {name: ($one | get id), label: ($one | get title), shape: "", bar: "", rows: []}
            }
        )
    )
    let below = (
        $kids | each { |one|
            let sub = (class_scope_of (($one | get path) | str join "/") $spaces $nodes $edges $notes)
            let held = {
                id: ($one | get id)
                title: ($one | get title)
                dir: "TB"
                state: false
                nodes: ($sub | get nodes)
                edges: ($sub | get edges)
                clusters: ($sub | get clusters)
            }
            if ($sub | get -o notes | default [] | is-empty) { $held } else { $held | upsert notes ($sub | get notes) }
        }
    )
    let mine = ($edges | where { |one| (($one | get chain) | str join "/") == $key } | each { |one| $one | get edge })
    let held_notes = ($notes | where { |one| (($one | get chain) | str join "/") == $key } | each { |one| $one | get note })
    let held = {nodes: $shown, edges: $mine, clusters: $below}
    if ($held_notes | is-empty) { return $held }
    $held | upsert notes $held_notes
}

# The graph a class block declares: its class boxes with the rows their bodies and
# member lines gave them — nested in the namespace containers the block drew — its
# relations, and the notes it carries. Every reject names the statement as written, its
# physical line, and the family the header declared.
export def parse_class [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let family = ($header | split row " " | first)
    if ($family != "classDiagram") and ($family != "classDiagram-v2") {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    let body = (($statements | skip 1) | to json --raw | from json)
    mut nodes = []
    mut edges = []
    mut notes = []
    mut spaces = []
    mut frames = []
    mut open_line = 0
    mut open_text = ""
    for entry in $body {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        let top = ($frames | last)
        if not ($frames | is-empty) and ($top | get kind) == "class" {
            if $statement == "}" {
                $frames = ($frames | take (($frames | length) - 1))
                continue
            }
            $nodes = (class_add_row $nodes ($top | get id) $statement (class_scope_key $frames))
            continue
        }
        if $statement == "}" {
            if ($frames | is-empty) {
                error make { msg: $"  line ($line): ($statement)\n  why: no class body to close" }
            }
            $frames = ($frames | take (($frames | length) - 1))
            continue
        }
        if ($statement | str starts-with "direction ") { continue }
        let note = (class_note_of $statement)
        if $note != null {
            $notes = ($notes | append $note)
            continue
        }
        let space = (class_namespace_of $statement)
        if $space != null {
            let id = ($space | get id)
            let path = ((class_scope_key $frames) | split row "/" | where { |one| $one != "" } | append $id)
            $spaces = (
                $spaces
                | append {id: $id, title: $id, path: $path, line: $line, statement: $statement}
            )
            $frames = ($frames | append {kind: "namespace", id: $id, line: $line, statement: $statement})
            continue
        }
        let box = (class_box_of $statement)
        if $box != null {
            $nodes = (class_declare $nodes ($box | get id) ($box | get label) (class_scope_key $frames))
            if ($box | get open) {
                $frames = ($frames | append {kind: "class", id: ($box | get id), line: $line, statement: $statement})
            }
            continue
        }
        let member = (class_member_of $statement)
        if $member != null {
            $nodes = (class_add_row $nodes ($member | get id) ($member | get text) (class_scope_key $frames))
            continue
        }
        let relation = (class_relation_of $statement)
        if $relation != null {
            if ($relation | get from) == ($relation | get to) {
                error make { msg: $"  line ($line): ($statement)\n  why: the edge connects ($relation | get from) to itself" }
            }
            $nodes = (class_declare $nodes ($relation | get from) "" (class_scope_key $frames))
            $nodes = (class_declare $nodes ($relation | get to) "" (class_scope_key $frames))
            $edges = (
                $edges
                | append {
                    from: ($relation | get from)
                    to: ($relation | get to)
                    label: ($relation | get label)
                    dashed: ($relation | get dashed)
                    thick: false
                    from_end: ($relation | get from_end)
                    to_end: ($relation | get to_end)
                }
            )
            continue
        }
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    if not ($frames | is-empty) {
        let left = ($frames | last)
        let why = (if ($left | get kind) == "namespace" { "namespace never closed" } else { "class body never closed" })
        error make { msg: $"  line ($left | get line): ($left | get statement)\n  why: ($why)" }
    }
    let spaces = $spaces
    let nodes = $nodes
    let scoped = (
        $edges
        | each { |one|
            let from = ($one | get from)
            let to = ($one | get to)
            let from_chain = (class_chain_of $from $nodes)
            let to_chain = (class_chain_of $to $nodes)
            let shared = (class_shared_depth $from_chain $to_chain)
            {
                chain: ($from_chain | take $shared)
                edge: (
                    $one
                    | upsert from (class_lifted $from $from_chain $shared)
                    | upsert to (class_lifted $to $to_chain $shared)
                )
            }
        }
    )
    # A note stands in the namespace of the class it annotates, so a note for a class
    # inside a namespace draws under its box inside the walls; a floating note names no
    # box and stays at the card's foot.
    let scoped_notes = (
        $notes
        | each { |one|
            let state = ($one | get state)
            let chain = (if $state == "" { null } else { class_chain_of $state $nodes })
            {chain: (if $chain == null { [] } else { $chain }), note: $one}
        }
    )
    let root = (class_scope_of "" $spaces $nodes $scoped $scoped_notes)
    let graph = {
        dir: "TB"
        state: false
        nodes: ($root | get nodes)
        edges: ($root | get edges)
        clusters: ($root | get clusters)
    }
    if (($root | get -o notes | default []) | is-empty) { return $graph }
    $graph | upsert notes ($root | get notes)
}

# The scope key of the namespace frames one class stands under: the open namespace ids
# joined by `/`, and empty where the block stands at the root.
def class_scope_key [frames: list] {
    $frames
    | where { |one| ($one | get kind) == "namespace" }
    | each { |one| $one | get id }
    | str join "/"
}

# The card for a class block: the namespace cards baked, the layered vertical card the
# graph draws, every line held to the width when the drawing stands wider, and the
# verbatim source for a block this renderer does not accept — the parse throws at the
# line it rejects.
export def render_class [content: string, width: int] {
    let parsed = (try { parse_class $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let graph = ($parsed | to json --raw | from json)
    let graph = (flow_cluster_cards $graph $width)
    let lines = (flow_rows_tb $graph false)
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
