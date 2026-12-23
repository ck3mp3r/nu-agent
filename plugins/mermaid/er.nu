# The er family: entity boxes carrying attribute rows, the crow's-foot relation ends
# and the relation labels. The parser answers the flowchart's own graph record shape,
# so the card draws through the landed layered walk with the multi-row box painter and
# the foot, bar and circle end glyphs.
use core.nu *
use grammar *
use ladder.nu [flow_line_fit]
use rows-tb *

# The relation ends, each with the composed kind it draws: a two-cell pair whose head
# stands at the box wall and whose tail stands one cell back along the run. Both the
# left-side and the right-side spelling of each end are read.
const ER_ENDS = [
    {token: "||", kind: "bar-bar"}
    {token: "|o", kind: "bar-circle"}
    {token: "o|", kind: "bar-circle"}
    {token: "}o", kind: "foot-circle"}
    {token: "o{", kind: "foot-circle"}
    {token: "}|", kind: "foot-bar"}
    {token: "|{", kind: "foot-bar"}
]

# The glyph pattern one relation end reads by, longest tokens first.
const ER_END_PATTERN = '\|\||\|o|o\||\}o|o\{|\}\||\|\{'

# Where an entity box stands in the node list, or `null` for one no statement named.
def er_index_of [nodes: list, id: string] {
    let held = ($nodes | enumerate | where { |one| ($one | get item | get name) == $id })
    if ($held | is-empty) { return null }
    $held | first | get index
}

# The node list with an entity box declared, its box carrying no rows until an
# attribute block or a mention gives it some.
def er_declare [nodes: list, id: string] {
    if (er_index_of $nodes $id) != null { return $nodes }
    $nodes | append {name: $id, label: $id, shape: "", bar: "", rows: []}
}

# The node list with one attribute row appended to an entity box.
def er_add_row [nodes: list, id: string, text: string] {
    let base = (er_declare $nodes $id)
    let at = (er_index_of $base $id)
    $base | update $at { |one| $one | upsert rows (($one | get rows) | append {kind: "text", text: $text}) }
}

# The kind one end token draws, or `null` for a token outside the table.
def er_end_kind [token: string] {
    let held = ($ER_ENDS | where { |one| ($one | get token) == $token } | first)
    if ($held | is-empty) { return null }
    $held | get kind
}

# The edge a relation statement declares: its two entities, the end kinds either side
# of its separator, whether the separator is dotted, and the label it trails. `null`
# answers a statement that is no relation.
def er_relation_of [statement: string] {
    let matched = (
        $statement
        | parse --regex ('^(?<a>[A-Za-z0-9_.\-]+)\s+(?<left>' + $ER_END_PATTERN + ')\s*(?<sep>--|\.\.)\s*(?<right>' + $ER_END_PATTERN + ')\s+(?<b>[A-Za-z0-9_.\-]+)(?:\s*:\s*(?<label>.+))?$')
        | to json --raw
        | from json
    )
    if ($matched | is-empty) { return null }
    let from_end = (er_end_kind ($matched.0 | get left))
    let to_end = (er_end_kind ($matched.0 | get right))
    if $from_end == null or $to_end == null { return null }
    {
        from: ($matched.0 | get a)
        to: ($matched.0 | get b)
        label: ($matched.0 | get -o label | default "" | str trim)
        dashed: (($matched.0 | get sep) == "..")
        from_end: $from_end
        to_end: $to_end
    }
}

# The graph an er block declares: its entity boxes with one row per attribute written,
# its relations, and nothing else. Every reject names the statement as written, its
# physical line, and the family the header named.
export def parse_er [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let family = ($header | split row " " | first)
    if $family != "erDiagram" {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    let body = (($statements | skip 1) | to json --raw | from json)
    mut nodes = []
    mut edges = []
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
            if ($statement | split row --regex '\s+' | length) < 2 {
                error make { msg: $"  line ($line): ($statement)\n  why: an attribute names a type and a name" }
            }
            $nodes = (er_add_row $nodes $open $statement)
            continue
        }
        if $statement == "}" {
            error make { msg: $"  line ($line): ($statement)\n  why: no entity block to close" }
        }
        let opener = (
            $statement
            | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)\s*\{$'
            | to json --raw
            | from json
        )
        if not ($opener | is-empty) {
            $nodes = (er_declare $nodes ($opener.0 | get id))
            $open = ($opener.0 | get id)
            $open_line = $line
            $open_text = $statement
            continue
        }
        let relation = (er_relation_of $statement)
        if $relation != null {
            if ($relation | get from) == ($relation | get to) {
                error make { msg: $"  line ($line): ($statement)\n  why: the edge connects ($relation | get from) to itself" }
            }
            $nodes = (er_declare $nodes ($relation | get from))
            $nodes = (er_declare $nodes ($relation | get to))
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
        if ($statement | split row --regex '\s+' | length) == 1 {
            $nodes = (er_declare $nodes $statement)
            continue
        }
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    if $open != "" {
        error make { msg: $"  line ($open_line): ($open_text)\n  why: entity block never closed" }
    }
    if ($nodes | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no nodes declared" }
    }
    {dir: "TB", state: false, nodes: $nodes, edges: $edges}
}

# The card for an er block: the layered vertical card the graph draws at a channel depth
# of four — the rows a two-cell end at either side of one relation fills — every line
# held to the width when the drawing stands wider, and the verbatim source for a block
# this renderer does not accept — the parse throws at the line it rejects.
export def render_er [content: string, width: int] {
    let parsed = (try { parse_er $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let graph = ($parsed | to json --raw | from json)
    let lines = (flow_rows_tb $graph false 4)
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
