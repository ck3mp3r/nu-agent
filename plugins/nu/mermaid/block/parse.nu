# The block family's parse: the `columns` count, the blocks a statement declares
# with their spans, the composites `block:<id>[:<span>]` opens, the `space` cells
# and the connectors between them, placed on the grid by author order.
use ../core.nu *
use ../grammar *

# The most column bands a block block may declare. A band holds a box at least three
# cells wide plus the two-cell gutter, so this many bands already stand wider than
# any card the renderer draws; a count past it is a typo, not a grid, and rejecting
# it here keeps the draw from allocating a band per declared column.
const BLOCK_COLUMNS_MAX = 32

# A label as the card shows it: trimmed, and the quotes a quoted label wraps
# stripped, which is the rule a container title reads by.
def block_label [text: string] {
    let written = ($text | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    if $quoted { $written | str substring 1..<(($written | str length) - 1) } else { $written }
}

# The span a `:<n>` tail names, one band for a block that names none.
def block_span_of [raw] {
    if $raw == null { return 1 }
    $raw | into int
}

# The label a block draws: the text its bracket names, or the id itself for a block
# that names none.
def block_node_label [id: string, label: string] {
    let text = (block_label $label)
    if $text == "" { return $id }
    $text
}

# The declarations one line carries: a block line names its blocks separated by
# blanks, and a blank inside a bracket, a paren or a brace belongs to the label it
# stands in, so the split only falls on a blank at the top level.
def block_decls_of [statement: string] {
    mut out = []
    mut held = ""
    mut depth = 0
    for ch in ($statement | split chars) {
        if $ch in ["[" "(" "{"] {
            $depth = $depth + 1
            $held = $held + $ch
        } else if $ch in ["]" ")" "}"] {
            $depth = (if $depth > 0 { $depth - 1 } else { 0 })
            $held = $held + $ch
        } else if ($ch == " " or $ch == "\t") and $depth == 0 {
            if $held != "" {
                $out = ($out | append $held)
                $held = ""
            }
        } else {
            $held = $held + $ch
        }
    }
    if $held != "" { $out = ($out | append $held) }
    $out
}

# One scope of a block block: its items, its edges and the column count its own
# `columns` line declares, inherited from the enclosing scope when it declares
# none. A `block:<id>[:<span>]` opens a composite whose own scope runs to its `end`.
# Every reject names the statement as written and the physical line it sits on.
def block_scope_of [entries: list, at: int, inherited, family: string, inner: bool] {
    let total = ($entries | length)
    mut items = []
    mut edges = []
    mut columns = $inherited
    mut index = $at
    while $index < $total {
        let entry = ($entries | get $index)
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        if $statement == "end" {
            if not $inner {
                error make { msg: $"  line ($line): ($statement)\n  why: no block to close" }
            }
            return {items: $items, edges: $edges, columns: $columns, next: ($index + 1), closed: true}
        }
        if ($statement | str starts-with "block:") {
            let opener = (
                $statement
                | parse --regex '^block:(?<id>[A-Za-z0-9_.\-]+)(?::(?<span>[0-9]+))?$'
                | to json --raw
                | from json
            )
            if ($opener | is-empty) {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            let sub = (block_scope_of $entries ($index + 1) $columns $family true)
            if not ($sub | get closed) {
                error make { msg: $"  line ($line): ($statement)\n  why: block never closed" }
            }
            $items = ($items | append {
                kind: "composite"
                id: ($opener.0 | get id)
                title: ($opener.0 | get id)
                span: (block_span_of ($opener.0 | get -o span))
                line: $line
                statement: $statement
                columns: ($sub | get columns)
                items: ($sub | get items)
                edges: ($sub | get edges)
            })
            $index = ($sub | get next)
            continue
        }
        if ($statement | str starts-with "columns ") {
            let named = ($statement | parse --regex '^columns\s+(?<n>.+)$' | to json --raw | from json)
            let word = (($named.0 | get n) | str trim)
            if $word == "auto" {
                error make { msg: $"  line ($line): ($statement)\n  why: the auto balance is not supported" }
            }
            let count = (try { $word | into int } catch { null })
            if $count == null or $count < 1 {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            if $count > $BLOCK_COLUMNS_MAX {
                error make { msg: $"  line ($line): ($statement)\n  why: the columns count is too large" }
            }
            $columns = $count
            $index = $index + 1
            continue
        }
        if $columns == null {
            error make { msg: $"  line ($line): ($statement)\n  why: columns is not declared" }
        }
        if ($statement | str starts-with "style ") or ($statement | str starts-with "classDef ") {
            $index = $index + 1
            continue
        }
        let read = (flow_edges_of $statement false)
        if $read != null {
            for pair in ($read | to json --raw | from json) {
                $edges = ($edges | append {
                    from: ($pair | get from | into string)
                    to: ($pair | get to | into string)
                    label: ($pair | get label | into string)
                    from_end: ($pair | get -o from_end | default "none")
                    to_end: ($pair | get -o to_end | default "arrow")
                    line: $line
                    statement: $statement
                })
            }
            $index = $index + 1
            continue
        }
        for decl in (block_decls_of $statement) {
            let tail = (
                $decl
                | parse --regex '^(?<node>.+?)(?::(?<span>[0-9]+))?$'
                | to json --raw
                | from json
            )
            let text = (($tail.0 | get node) | str trim)
            let span = (block_span_of ($tail.0 | get -o span))
            if $text == "space" {
                $items = ($items | append {kind: "space", span: $span, line: $line, statement: $statement})
                continue
            }
            let node = (flow_endpoint_of $text)
            if $node == null {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            if $span > $columns {
                error make { msg: $"  line ($line): ($statement)\n  why: the span is wider than the columns" }
            }
            $items = ($items | append {
                kind: "block"
                id: ($node | get id)
                label: (block_node_label ($node | get id) ($node | get label))
                shape: ($node | get shape)
                span: $span
                line: $line
                statement: $statement
            })
        }
        $index = $index + 1
    }
    {items: $items, edges: $edges, columns: $columns, next: $index, closed: false}
}

# The items of one scope placed on the grid: each takes the next free band of its
# row and wraps to the next row when its span does not fit the bands that remain.
# A composite's own items are placed by the columns its scope declares.
def block_place [items: list, columns: int] {
    mut out = []
    mut row = 0
    mut col = 0
    for item in $items {
        let span = ($item | get span)
        if $span > $columns {
            error make { msg: $"  line ($item | get line): ($item | get statement)\n  why: the span is wider than the columns" }
        }
        if ($col + $span) > $columns {
            $row = $row + 1
            $col = 0
        }
        let placed = ($item | upsert row $row | upsert col $col)
        let placed = (
            if ($placed | get kind) == "composite" {
                $placed | upsert items (block_place ($placed | get items) ($placed | get columns))
            } else {
                $placed
            }
        )
        $out = ($out | append $placed)
        $col = $col + $span
    }
    $out
}

# The placed box an id names in one scope, or `null` for an id the scope does not
# draw as a box.
def block_box_of [items: list, id: string] {
    let held = (
        $items | where { |one| ($one | get kind) == "block" and ($one | get id) == $id }
    )
    if ($held | is-empty) { return null }
    $held | first
}

# The connectors of one scope checked: each links two boxes of the scope, and one that
# names a box the scope does not draw throws. A box connected to itself has no run
# this renderer draws, so it throws too; the boxes a connector joins stand wherever
# their grid placement put them, and the draw joins them however they stand.
def block_verify [items: list, edges: list] {
    for edge in $edges {
        if ($edge | get from) == ($edge | get to) {
            error make { msg: $"  line ($edge | get line): ($edge | get statement)\n  why: a box cannot connect to itself" }
        }
        let from = (block_box_of $items ($edge | get from))
        let to = (block_box_of $items ($edge | get to))
        if $from == null {
            error make { msg: $"  line ($edge | get line): ($edge | get statement)\n  why: no block named ($edge | get from)" }
        }
        if $to == null {
            error make { msg: $"  line ($edge | get line): ($edge | get statement)\n  why: no block named ($edge | get to)" }
        }
    }
    for item in ($items | where { |one| ($one | get kind) == "composite" }) {
        block_verify ($item | get items) ($item | get edges)
    }
}

# The grid record a block block declares: its columns, its placed items — every
# composite carrying its own placed items — and its connectors, checked against the
# boxes the scope draws.
export def parse_block [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let words = ($header | str replace --all --regex '\s+' " " | split row " ")
    let family = ($words | first)
    if ($family != "block") and ($family != "block-beta") {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    if ($words | length) > 1 {
        error make { msg: $"  line ($header_line): ($header)\n  why: not a recognizable ($family) statement" }
    }
    let body = (($statements | skip 1) | to json --raw | from json)
    let scope = (block_scope_of $body 0 null $family false)
    if ($scope | get columns) == null {
        error make { msg: $"  line ($header_line): ($header)\n  why: columns is not declared" }
    }
    let items = (block_place ($scope | get items) ($scope | get columns))
    block_verify $items ($scope | get edges)
    {family: $family, columns: ($scope | get columns), items: $items, edges: ($scope | get edges)}
}
