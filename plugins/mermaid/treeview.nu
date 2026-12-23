# The treeView family: a directory-like hierarchy drawn as box-drawing rows — one text
# row per node, each non-root row prefixed by its ancestor rails and its `├─` or `└─`
# connector. Structure comes from the input's indentation or from the box-drawing
# connectors it carries; the output rows always draw the family's own connectors.
use core.nu *
use grammar *
use ladder.nu [flow_line_fit]

# One node line split into its label and its description: the `## text` after the label
# rides the row under it, the `:::class` and `icon(name)` suffixes accept and draw
# nothing, and a quoted label loses its quotes. `null` answers a line with no label
# left, or one that opens with a foreign shape's brackets.
def treeview_node_of [text: string] {
    let written = ($text | str trim)
    mut rest = $written
    mut desc = ""
    let marked = ($rest | parse --regex '^(?<label>.*?)\s*##\s*(?<desc>.*)$' | to json --raw | from json)
    if not ($marked | is-empty) {
        $rest = ($marked.0 | get label | str trim)
        $desc = ($marked.0 | get desc | str trim)
    }
    mut trimmed = $rest
    loop {
        let before = $trimmed
        $trimmed = ($trimmed | str replace --regex '\s*icon\([^)]*\)\s*$' "" | str trim)
        $trimmed = ($trimmed | str replace --regex '\s*:::[A-Za-z0-9_.\-]+\s*$' "" | str trim)
        if $trimmed == $before { break }
    }
    let unquoted = ($trimmed | parse --regex '^"(?<text>[^"]*)"$' | to json --raw | from json)
    let label = (if ($unquoted | is-empty) { $trimmed } else { $unquoted.0 | get text })
    if $label == "" or ($label =~ '^\(\(|^\{\{|^\)\(|^\)\)') {
        return {bad: true}
    }
    {label: $label, desc: $desc}
}

# One line of a box-drawing input: the depth its connector column names, the cell
# prefix it carries, and the node text after the connector. `null` answers a line that
# carries no connector.
def treeview_boxed_of [text: string] {
    let parsed = (
        $text
        | parse --regex '^(?<deep>(?:(?:│|┃| )   )*)(?:├|└|┣|┗)(?:─|━)+\s*(?<label>.+)$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {depth: ((((($parsed.0 | get deep | str length) / 4) | into int) + 1)), text: ($parsed.0 | get label | str trim)}
}

# The record a treeView block declares: its nodes in declaration order, each with the
# label and description it draws, the depth it sits at, the index of its parent, and
# whether a later sibling stands at its level. Both input modes build the one record:
# the indentation mode reads depth from the relative indentation (tabs expanded first),
# the box-drawing mode from the connector column. Every reject names the statement as
# written, its physical line, and the header the block declared.
export def parse_treeview [content: string] {
    let stripped = (strip_frontmatter $content)
    let dropped = (($content | lines | length) - ($stripped | lines | length))
    let body = (
        $stripped
        | lines
        | enumerate
        | each { |row|
            let raw = ($row.item | str replace --all "\t" "    " | str trim --right)
            let text = ($raw | str trim)
            {line: ($row.index + 1 + $dropped), raw: $raw, text: $text}
        }
        | where { |row| $row.text != "" and not ($row.text | str starts-with "%%") }
    )
    if ($body | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let head = ($body | first)
    let family = ($head.text | split row " " | first)
    if $family != "treeView" and $family != "treeView-beta" {
        error make { msg: $"  line ($head.line): ($family)\n  why: unknown family" }
    }
    let rest = ($body | skip 1)
    if ($rest | is-empty) {
        error make { msg: $"  line ($head.line): ($head.text)\n  why: no nodes declared" }
    }
    let base = ($rest | get raw | each { |raw| ($raw | str length) - (($raw | str trim) | str length) } | math min)
    let rows = (
        $rest
        | each { |row|
            {
                line: ($row.line)
                text: ($row.text)
                indent: ((($row.raw | str length) - ($row.text | str length)) - $base)
                full: ($row.raw | str substring $base..)
            }
        }
    )
    let boxed = ($rows | any { |row| (treeview_boxed_of $row.full) != null })
    mut nodes = []
    mut indents = []
    mut step = 0
    for row in $rows {
        let line = ($row.line)
        let text = ($row.text)
        mut depth = 0
        mut written = $text
        if $boxed {
            let parsed = (treeview_boxed_of ($row | get full))
            if $parsed == null {
                if not ($nodes | is-empty) {
                    error make { msg: $"  line ($line): ($text)\n  why: not a recognizable ($family) statement" }
                }
            } else {
                $depth = ($parsed | get depth)
                $written = ($parsed | get text)
            }
        }
        let node = (treeview_node_of $written)
        if ($node | get -o bad | default false) {
            error make { msg: $"  line ($line): ($text)\n  why: not a recognizable ($family) statement" }
        }
        let label = ($node | get label)
        if ($nodes | is-empty) {
            $depth = 0
            $indents = [$row.indent]
        } else if not $boxed {
            let last = ($indents | last)
            if $row.indent > $last {
                if $step == 0 { $step = ($row.indent - $last) }
                if ($row.indent - $last) != $step {
                    error make { msg: $"  line ($line): ($text)\n  why: the node ($label) jumps more than one level" }
                }
                $depth = ($indents | length)
                $indents = ($indents | append $row.indent)
            } else if $row.indent == $last {
                $depth = (($indents | length) - 1)
            } else {
                let held = ($indents | enumerate | where { |one| ($one | get item) == $row.indent } | last)
                if ($held | is-empty) {
                    error make { msg: $"  line ($line): ($text)\n  why: the node ($label) jumps more than one level" }
                }
                $depth = ($held | get index)
                $indents = ($indents | first ($depth + 1))
            }
        }
        let prev = (if ($nodes | is-empty) { 0 } else { $nodes | last | get depth })
        if not ($nodes | is-empty) and $depth > ($prev + 1) {
            error make { msg: $"  line ($line): ($text)\n  why: the node ($label) jumps more than one level" }
        }
        let parent = (
            if $depth == 0 {
                -1
            } else {
                ($nodes | enumerate | where { |one| ($one | get item | get depth) == ($depth - 1) } | last | get index)
            }
        )
        $nodes = ($nodes | append {label: $label, desc: ($node | get desc), depth: $depth, parent: $parent})
    }
    let held = ($nodes | enumerate | each { |one| {index: ($one | get index), depth: ($one | get item | get depth)} })
    let later = (
        $held
        | each { |one|
            let depth = ($one | get depth)
            let next = ($held | skip (($one | get index) + 1) | where { |row| ($row | get depth) <= $depth } | first)
            if ($next | is-empty) { false } else { ($next | get depth) == $depth }
        }
    )
    {nodes: ($nodes | enumerate | each { |one| ($one | get item | upsert later ($later | get $one.index)) }), family: $family}
}

# The rows one tree draws: the root bare, then one row per node in declaration order,
# its ancestor rails and its `├─ ` or `└─ ` connector before the label the width leaves
# room for, and a description's own row under its label where the node carries one.
def treeview_lines [plan: record, width: int] {
    let nodes = ($plan | get nodes)
    mut out = []
    for held in $nodes {
        let depth = ($held | get depth)
        mut chain = []
        mut at = ($held | get parent)
        while $at > 0 {
            $chain = ($chain | prepend $at)
            $at = ($nodes | get $at | get parent)
        }
        let rails = ($chain | each { |one| if ($nodes | get $one | get later) { "│ " } else { "  " } } | str join "")
        let prefix = ($rails + (if $depth == 0 { "" } else if ($held | get later) { "├─ " } else { "└─ " }))
        let body = ($held | get -o desc | default "")
        let room = ([($width - ($prefix | str length)) 1] | math max)
        $out = ($out | append ($prefix + (label_cut ($held | get label) $room)))
        if $body != "" {
            let pad = ($rails + (if $depth == 0 { "" } else { "   " }))
            let dro = ([($width - ($pad | str length)) 1] | math max)
            $out = ($out | append ($pad + (label_cut $body $dro)))
        }
    }
    $out
}

# The card for a treeView block: one row per node, each held to the width, and the
# verbatim source for a block this renderer does not accept — the parse throws at the
# line it rejects.
export def render_treeview [content: string, width: int] {
    let parsed = (try { parse_treeview $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let plan = ($parsed | to json --raw | from json)
    treeview_lines $plan $width | each { |row| flow_line_fit $row $width } | str join "\n"
}
