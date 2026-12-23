# The requirement family: typed requirement and element boxes with their field rows,
# and the relation edges between them. The parser answers the flowchart's own graph
# record shape, so the card draws through the landed layered walk with the multi-row
# box painter.
use core.nu *
use grammar *
use ladder.nu [flow_line_fit]
use rows-tb *

# The box kinds the family draws, each the title its box carries.
const REQUIREMENT_KINDS = [
    "requirement"
    "functionalRequirement"
    "interfaceRequirement"
    "performanceRequirement"
    "physicalRequirement"
    "designConstraint"
    "element"
]

# The relation verbs a statement may name between its two ids.
const REQUIREMENT_RELATIONS = ["contains" "copies" "derives" "refines" "satisfies" "traces" "verifies"]

# The node list with one field row appended to a box, the row drawn as written.
def requirement_add_row [nodes: list, id: string, text: string] {
    let at = (($nodes | enumerate | where { |one| ($one | get item | get name) == $id } | first) | get index)
    $nodes | update $at { |one| $one | upsert rows (($one | get rows) | append {kind: "text", text: $text}) }
}

# The graph a requirement block declares: its boxes — each titled with the kind it was
# declared as and carrying its name as the first row, then one row per field line as
# written — and its relations, which connect declared ids only. Every reject names the
# statement as written, its physical line, and the family the header declared.
export def parse_requirement [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let family = ($header | split row " " | first)
    if $family != "requirementDiagram" {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    let body = (($statements | skip 1) | to json --raw | from json)
    mut nodes = []
    mut relations = []
    mut open = ""
    mut open_line = 0
    mut open_text = ""
    for entry in $body {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        if $open != "" {
            if $statement == "}" {
                $open = ""
                continue
            }
            $nodes = (requirement_add_row $nodes $open $statement)
            continue
        }
        if $statement == "}" {
            error make { msg: $"  line ($line): ($statement)\n  why: no box to close" }
        }
        let opener = (
            $statement
            | parse --regex '^(?<kind>[A-Za-z]+)\s+(?<name>[A-Za-z0-9_.\-]+)\s*\{$'
            | to json --raw
            | from json
        )
        if not ($opener | is-empty) {
            let kind = ($opener.0 | get kind)
            if not ($kind in $REQUIREMENT_KINDS) {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            let name = ($opener.0 | get name)
            $nodes = ($nodes | append {
                name: $name
                label: $kind
                shape: ""
                bar: ""
                rows: [{kind: "text", text: $name}]
            })
            $open = $name
            $open_line = $line
            $open_text = $statement
            continue
        }
        let relation = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+)\s*-\s*(?<rel>[A-Za-z]+)\s*->\s*(?<b>[A-Za-z0-9_.\-]+)$'
            | to json --raw
            | from json
        )
        if not ($relation | is-empty) {
            let verb = ($relation.0 | get rel)
            if not ($verb in $REQUIREMENT_RELATIONS) {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            $relations = (
                $relations
                | append {
                    from: ($relation.0 | get a)
                    to: ($relation.0 | get b)
                    line: $line
                    statement: $statement
                }
            )
            continue
        }
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    if $open != "" {
        error make { msg: $"  line ($open_line): ($open_text)\n  why: box never closed" }
    }
    if ($nodes | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no nodes declared" }
    }
    let ids = ($nodes | each { |one| $one | get name })
    let edges = (
        $relations
        | each { |one|
            let from = ($one | get from)
            let to = ($one | get to)
            if not ($from in $ids) {
                error make { msg: $"  line ($one | get line): ($one | get statement)\n  why: the id ($from) is not declared" }
            }
            if not ($to in $ids) {
                error make { msg: $"  line ($one | get line): ($one | get statement)\n  why: the id ($to) is not declared" }
            }
            if $from == $to {
                error make { msg: $"  line ($one | get line): ($one | get statement)\n  why: the edge connects ($from) to itself" }
            }
            {
                from: $from
                to: $to
                label: ""
                dashed: false
                thick: false
                from_end: "none"
                to_end: "arrow"
            }
        }
    )
    {dir: "TB", state: false, nodes: $nodes, edges: $edges}
}

# The card for a requirement block: the layered vertical card the graph draws, every
# line held to the width when the drawing stands wider, and the verbatim source for a
# block this renderer does not accept — the parse throws at the line it rejects.
export def render_requirement [content: string, width: int] {
    let parsed = (try { parse_requirement $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let graph = ($parsed | to json --raw | from json)
    let lines = (flow_rows_tb $graph false)
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
