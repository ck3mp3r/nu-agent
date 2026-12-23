# The agentflow family's statement translation: a `flow` header becomes the
# `subgraph` container the tree reader pairs with `end`, and a node declaration
# carrying an `@{ shape: <alias> }` tail draws the engine shape its alias maps to.
# Every other statement passes through verbatim and keeps its line, so a later
# flow reject names the statement as written.

# The engine shape each agentflow alias draws: the round, subroutine, leaning,
# curly, stadium and hexagon bracket forms the endpoint reader already draws. A
# `lin-doc` has no engine glyph, so `refdoc` takes the closest box the engine has.
const AGENTFLOW_SHAPES = [
    {alias: "task", open: "(", close: ")"}
    {alias: "tool", open: "[[", close: "]]"}
    {alias: "input", open: "[/", close: "/]"}
    {alias: "decision", open: "{", close: "}"}
    {alias: "refdoc", open: "([", close: "])"}
    {alias: "action", open: "{{", close: "}}"}
]

# A label as the card shows it: trimmed, and the quotes a quoted label wraps
# stripped, which is the rule a container title reads by.
def agentflow_label [text: string] {
    let written = ($text | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    if $quoted { $written | str substring 1..<(($written | str length) - 1) } else { $written }
}

# The `subgraph` header a `flow` declaration opens: its id and the title its
# bracket names, the quotes stripped the way the tree reader strips them. `null`
# answers a statement that opens no flow.
def agentflow_flow_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^flow\s+(?<id>[A-Za-z0-9_.\-]+)(?:\s*\[(?<title>[^\]]*)\])?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let id = ($parsed.0 | get id)
    let title = (agentflow_label ($parsed.0 | get -o title | default ""))
    if $title == "" { return {statement: ("subgraph " + $id)} }
    {statement: ("subgraph " + $id + "[" + $title + "]")}
}

# The node one alias names: the brackets its engine shape draws around the label
# the declaration carries, or the id itself where the declaration names no label.
# `null` answers an alias outside the table.
def agentflow_shape_of [id: string, label: string, alias: string] {
    let shape = ($AGENTFLOW_SHAPES | where { |one| ($one | get alias) == $alias } | first)
    if ($shape | is-empty) { return null }
    let text = (if $label == "" { $id } else { $label })
    $"($id)($shape.open)($text)($shape.close)"
}

# The engine node a statement carrying an `@{ shape: <alias> }` tail declares.
# `null` answers a statement with no tail, which passes through unread. A tail the
# shape grammar does not name, a declaration the tail hangs off that names no node,
# and an alias outside the table all throw, naming the statement as written and
# its line.
def agentflow_node_of [statement: string, line: int, family: string] {
    if not ($statement | str contains "@{") { return null }
    let tail = (
        $statement
        | parse --regex '^(?<head>.+?)@\{\s*shape:\s*(?<alias>[A-Za-z0-9-]+)\s*\}$'
        | to json --raw
        | from json
    )
    if ($tail | is-empty) {
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    let decl = (
        $tail.0
        | get head
        | str trim
        | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)(?:\[(?<label>[^\]]*)\])?$'
        | to json --raw
        | from json
    )
    if ($decl | is-empty) {
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    let id = ($decl.0 | get id)
    let label = (agentflow_label ($decl.0 | get -o label | default ""))
    let alias = ($tail.0 | get alias)
    let node = (agentflow_shape_of $id $label $alias)
    if $node == null {
        error make { msg: $"  line ($line): ($statement)\n  why: unknown agentflow shape" }
    }
    $node
}

# The flowchart statements an agentflow block reads: every `flow` header its
# `subgraph`, every `@{ shape: … }` node its engine bracket, and every other
# statement as the block wrote it. A `flow` the block leaves open throws, naming
# the header the block wrote and its line — the tree reader would otherwise name
# the `subgraph` this translation made of it.
export def agentflow_of [entries: list, family: string] {
    mut out = []
    mut open = []
    for entry in $entries {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        let flow = (agentflow_flow_of $statement)
        if $flow != null {
            $open = ($open | append $entry)
            $out = ($out | append {line: $line, statement: ($flow | get statement)})
            continue
        }
        if $statement == "end" and not ($open | is-empty) {
            $open = ($open | take (($open | length) - 1))
            $out = ($out | append $entry)
            continue
        }
        let node = (agentflow_node_of $statement $line $family)
        if $node != null {
            $out = ($out | append {line: $line, statement: $node})
            continue
        }
        $out = ($out | append $entry)
    }
    if not ($open | is-empty) {
        let opener = ($open | last)
        error make { msg: $"  line ($opener | get line): ($opener | get statement)\n  why: flow never closed" }
    }
    $out
}
