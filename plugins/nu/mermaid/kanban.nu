# The kanban family: columns of cards — one box per column, its name the title row and
# one member row per card — painted with the landed rows box and label cut, the columns
# side by side in declaration order.
use core.nu *
use grammar *
use ladder.nu [flow_line_fit]
use draw.nu *

# One column or card line: its `@{ key: value, ... }` suffix accepts and draws nothing, a
# quoted text loses its quotes and `id["Label"]` draws its label. `bad` answers a line
# with no label left, or one that opens a foreign shape's brackets.
def kanban_node_of [text: string] {
    let written = ($text | str replace --regex '\s*@\{[^}]*\}\s*$' "" | str trim)
    let quoted = ($written | parse --regex '^"(?<text>[^"]*)"$' | to json --raw | from json)
    if not ($quoted | is-empty) {
        let text = ($quoted.0 | get text)
        return (if $text == "" { {bad: true} } else { {label: $text} })
    }
    let labelled = ($written | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)\["(?<label>[^"]*)"\]$' | to json --raw | from json)
    if not ($labelled | is-empty) {
        return {label: ($labelled.0 | get label)}
    }
    if $written == "" or ($written =~ '^\(\(|^\{\{|^\)\(|^\)\)|^\[\[|^\[\(|^\[/|^\[\\') {
        return {bad: true}
    }
    {label: $written}
}

# The record a kanban block declares: its columns in declaration order, each with the
# card texts it carries in authored order. Depth-1 lines name the columns and deeper
# lines the cards of the column before them; a card that lands off its column's one
# nesting level rejects. Every reject names the statement as written, its physical
# line, and the family the header declared.
export def parse_kanban [content: string] {
    let stripped = (strip_frontmatter $content)
    let dropped = (($content | lines | length) - ($stripped | lines | length))
    let body = (
        $stripped
        | lines
        | enumerate
        | each { |row|
            let raw = ($row.item | str replace --all "\t" "    " | str trim --right)
            {line: ($row.index + 1 + $dropped), indent: (($raw | str length) - (($raw | str trim) | str length)), text: ($raw | str trim)}
        }
        | where { |row| $row.text != "" and not ($row.text | str starts-with "%%") }
    )
    if ($body | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let head = ($body | first)
    let family = ($head.text | split row " " | first)
    if $family != "kanban" {
        error make { msg: $"  line ($head.line): ($family)\n  why: unknown family" }
    }
    let rest = ($body | skip 1)
    if ($rest | is-empty) {
        error make { msg: $"  line ($head.line): ($head.text)\n  why: no nodes declared" }
    }
    let base = ($rest | get indent | math min)
    mut columns = []
    mut step = 0
    for row in $rest {
        let line = ($row.line)
        let text = ($row.text)
        let indent = ($row.indent - $base)
        let node = (kanban_node_of $text)
        if ($node | get -o bad | default false) {
            error make { msg: $"  line ($line): ($text)\n  why: not a recognizable ($family) statement" }
        }
        let label = ($node | get label)
        if $indent == 0 {
            $columns = ($columns | append {name: $label, cards: []})
            continue
        }
        if ($columns | is-empty) {
            error make { msg: $"  line ($line): ($text)\n  why: the card ($label) jumps more than one level" }
        }
        if $step == 0 { $step = $indent }
        if $indent != $step {
            error make { msg: $"  line ($line): ($text)\n  why: the card ($label) jumps more than one level" }
        }
        let last = ($columns | length) - 1
        $columns = (
            $columns
            | enumerate
            | each { |one|
                if ($one | get index) == $last {
                    ($one | get item | upsert cards (($one | get item | get cards) | append $label))
                } else {
                    $one | get item
                }
            }
        )
    }
    {columns: $columns}
}

# The longest line one column carries, its name or any of its cards.
def kanban_longest [plan: record] {
    mut longest = 1
    for column in ($plan | get columns) {
        for text in ([($column | get name)] | append ($column | get cards)) {
            let span = ($text | str length -g)
            if $span > $longest { $longest = $span }
        }
    }
    $longest
}

# The span one column box draws at the label budget `cut`: its longest line and a blank
# either side, never narrower than the narrowest box body.
def kanban_span [column: record, cut: int] {
    let texts = ([($column | get name)] | append ($column | get cards))
    let longest = (
        $texts
        | each { |text| (label_cut $text $cut) | str length -g }
        | append 1
        | math max
    )
    let body = ([($longest + 2) $FLOW_BODY_MIN] | math max)
    $body + 2
}

# One card's lines at the label budget `cut`: the column boxes left to right, one blank
# between bands, each band as wide as the longest line its own column carries, the
# column name the title row and one member row per card under it.
def kanban_lines [plan: record, cut: int] {
    let spans = (($plan | get columns) | each { |one| kanban_span $one $cut })
    let total = (($spans | math sum) + (($spans | length) - 1))
    let height = (
        $plan
        | get columns
        | each { |one| 3 + (($one | get cards) | length) }
        | math max
    )
    mut grid = (grid_new $height $total)
    mut left = 0
    for column in ($plan | get columns) {
        let span = (kanban_span $column $cut)
        let rows = (
            ($column | get cards)
            | each { |card| {kind: "text", text: (label_cut $card ($span - 4))} }
        )
        $grid = (flow_rows_box $grid $left 0 $span (label_cut ($column | get name) ($span - 4)) $rows false $total)
        $left = ($left + $span + 1)
    }
    mut out = ($grid | each { |row| $row | str join "" | str trim --right })
    while (($out | length) > 0) and (($out | last) == "") {
        $out = ($out | drop 1)
    }
    $out
}

# Whether every line of a drawing fits the card after its trailing blanks drop.
def kanban_lines_fit [lines: list, width: int] {
    $lines | all { |row| ($row | str trim --right | str length -g) <= $width }
}

# The card for a kanban block: the label budget shrunk until the drawing fits the card,
# every line held to the width, and the verbatim source for a block this renderer does
# not accept — the parse throws at the line it rejects.
export def render_kanban [content: string, width: int] {
    let parsed = (try { parse_kanban $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let plan = ($parsed | to json --raw | from json)
    mut cut = (kanban_longest $plan)
    mut lines = (kanban_lines $plan $cut)
    while (not (kanban_lines_fit $lines $width)) and $cut > 1 {
        $cut = $cut - 1
        $lines = (kanban_lines $plan $cut)
    }
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
