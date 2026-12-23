# The mindmap family: an indentation tree drawn by its own arrangement — the root at the
# top centre, its branches split left and right below on one rail a side — with the
# landed box painters and label cut.
use core.nu *
use ladder.nu [flow_line_fit]
use draw.nu *

# The node one line names: its id, the label the card shows and the shape the box draws.
# `null` answers a line that is no node this renderer draws; an empty text or a shape
# outside the accepted forms rejects with `bad`.
def mindmap_node_of [text: string] {
    let written = ($text | str trim | str replace --regex '\s*::icon\([^)]*\)\s*$' "" | str trim)
    if $written == "" { return {bad: true} }
    if ($written =~ '^\(\(|^\{\{|^\)\(|^\)\)') { return {bad: true} }
    let bare = (
        if ($written | str starts-with "(") and ($written | str ends-with ")") {
            $written | str substring 1..<(($written | str length) - 1) | str trim
        } else {
            ""
        }
    )
    let shape = (if $bare != "" { "round" } else { "" })
    let inner = (if $bare != "" { $bare } else { $written })
    let labelled = ($inner | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)\["(?<label>[^"]*)"\]$' | to json --raw | from json)
    if not ($labelled | is-empty) {
        return {id: ($labelled.0 | get id), label: ($labelled.0 | get label), shape: $shape}
    }
    let quoted = ($inner | parse --regex '^"(?<text>[^"]*)"$' | to json --raw | from json)
    if not ($quoted | is-empty) {
        let text = ($quoted.0 | get text)
        return {id: $text, label: $text, shape: $shape}
    }
    {id: $inner, label: $inner, shape: $shape}
}

# The tree a mindmap block declares: the first body line is the root, and each later line
# nests one level deeper where it is indented deeper than the line before it, stays a
# sibling where it is indented the same, and closes nesting where it is indented less.
# The step between two levels is the first nesting's indent, so a line that jumps more
# than that rejects, as does a line that lands between two levels.
export def parse_mindmap [content: string] {
    let stripped = (strip_frontmatter $content)
    let dropped = (($content | lines | length) - ($stripped | lines | length))
    let lines = ($stripped | lines | enumerate)
    let body = (
        $lines
        | where { |row|
            let text = ($row.item | str trim)
            $text != "" and not ($text | str starts-with "%%")
        }
        | each { |row|
            let raw = ($row.item)
            let text = ($raw | str trim)
            let indent = (($raw | str length) - ($text | str length))
            {line: ($row.index + 1 + $dropped), indent: $indent, text: $text}
        }
    )
    if ($body | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let head = ($body | first)
    let family = ($head.text | split row " " | first)
    if $family != "mindmap" {
        error make { msg: $"  line ($head.line): ($family)\n  why: unknown family" }
    }
    let rest = ($body | skip 1)
    if ($rest | is-empty) {
        error make { msg: $"  line ($head.line): ($head.text)\n  why: no nodes declared" }
    }
    mut entries = []
    mut chain = []
    mut indents = []
    mut step = 0
    mut prev_indent = 0
    mut prev_depth = 0
    mut order = 0
    for row in $rest {
        let text = ($row.text)
        let line = ($row.line)
        let indent = ($row.indent)
        let parsed = (mindmap_node_of $text)
        if ($parsed | get -o bad | default false) {
            error make { msg: $"  line ($line): ($text)\n  why: not a recognizable mindmap statement" }
        }
        if ($entries | is-empty) {
            $entries = ($entries | append {id: ($parsed | get id), label: ($parsed | get label), shape: ($parsed | get shape), parent: "", order: 0})
            $chain = [($parsed | get id)]
            $indents = [$indent]
            $prev_indent = $indent
            $prev_depth = 0
            $order = 1
            continue
        }
        mut depth = 0
        if $indent > $prev_indent {
            if $step == 0 { $step = ($indent - $prev_indent) }
            if ($indent - $prev_indent) != $step {
                error make { msg: $"  line ($line): ($text)\n  why: the node ($parsed | get label) jumps more than one level" }
            }
            $depth = ($prev_depth + 1)
        } else if $indent == $prev_indent {
            $depth = $prev_depth
        } else {
            let held = (
                $indents | enumerate | where { |one| ($one | get item) > $indent } | first
            )
            if ($held | is-empty) {
                error make { msg: $"  line ($line): ($text)\n  why: the node ($parsed | get label) jumps more than one level" }
            }
            $depth = ($held | get index)
        }
        let parent = (if $depth == 0 { "" } else { $chain | get ($depth - 1) })
        if $depth == 0 {
            error make { msg: $"  line ($line): ($text)\n  why: the node ($parsed | get label) jumps more than one level" }
        }
        let id = ($parsed | get id)
        if not ($entries | any { |one| ($one | get id) == $id }) {
            $entries = (
                $entries
                | append {id: $id, label: ($parsed | get label), shape: ($parsed | get shape), parent: $parent, order: $order}
            )
            $order = $order + 1
        }
        $chain = (($chain | take $depth) | append $id)
        $indents = (($indents | take $depth) | append $indent)
        $prev_indent = $indent
        $prev_depth = $depth
    }
    let root = ($entries | first)
    mindmap_tree $root ($entries | skip 1)
}

# The tree record of one node and the entries that name it as their parent, in authored
# order.
def mindmap_tree [node: record, entries: list] {
    let kids = ($entries | where { |one| ($one | get parent) == ($node | get id) } | sort-by order)
    {
        id: ($node | get id)
        label: ($node | get label)
        shape: ($node | get shape)
        children: ($kids | each { |one| mindmap_tree $one ($entries | where { |x| ($x | get id) != ($one | get id) }) })
    }
}

# The longest label the tree carries.
def mindmap_longest [node: record] {
    mut longest = (($node | get label) | str length -g)
    for child in ($node | get children) {
        let below = (mindmap_longest $child)
        if $below > $longest { $longest = $below }
    }
    $longest
}

# The nodes of one side: the root's children of that parity in authored order, each with
# its own subtree in first-seen order.
def mindmap_side_of [kids: list, parity: int] {
    mut out = []
    for one in ($kids | enumerate | where { |one| ($one.index mod 2) == $parity }) {
        $out = ($out | append (mindmap_preorder ($one | get item)))
    }
    $out
}

# One node followed by its subtree, first-seen order.
def mindmap_preorder [node: record] {
    mut out = [$node]
    for child in ($node | get children) {
        $out = ($out | append (mindmap_preorder $child))
    }
    $out
}

# The width one box takes: its label between the two walls, never narrower than five.
def mindmap_box_width [shape: string, label: string] {
    ([5 ((($label | str length -g) + 4 + (flow_shape_extra $shape)))] | math max)
}

# One side's boxes, stacked from `start` down at three rows each.
def mindmap_stack [nodes: list, cut: int, start: int] {
    mut out = []
    mut at = $start
    for node in $nodes {
        let label = (label_cut ($node | get label) $cut)
        $out = ($out | append {top: $at, wide: (mindmap_box_width ($node | get shape) $label), label: $label, shape: ($node | get shape)})
        $at = $at + 3
    }
    $out
}

# One side's rail: a turn off the root's wall at the root's middle row, a vertical run
# down the side, and a joint on each stacked box's middle row reached by a run from that
# box's wall.
def mindmap_rail [grid: list, boxes: list, rail: int, wall: int, edge_of: int, leftward: bool] {
    mut out = $grid
    let last = ((($boxes | length) - 1) * 3) + 5
    for row in 1..=($last) {
        $out = (grid_put $out $rail $row "│")
    }
    let lo = ([$rail $wall] | math min) + 1
    let hi = ([$rail $wall] | math max) - 1
    for at in $lo..=$hi { $out = (grid_put $out $at 1 "─") }
    $out = (grid_put $out $rail 1 (if $leftward { "┌" } else { "┐" }))
    for index in 0..<($boxes | length) {
        let box = ($boxes | get $index)
        let mid = (($box | get top) + 1)
        let last_one = ($index == (($boxes | length) - 1))
        let joint = (
            if $leftward {
                if $last_one { "┘" } else { "┤" }
            } else {
                if $last_one { "└" } else { "├" }
            }
        )
        $out = (grid_put $out $rail $mid $joint)
        let from = (if $leftward { ($box | get wide) } else { $rail + 1 })
        let to = (if $leftward { $rail - 1 } else { $edge_of - 1 })
        for at in $from..=$to { $out = (grid_put $out $at $mid "─") }
    }
    $out
}

# One card's lines at the label budget `cut`: the root box on its top-centre band, the
# left column and its rail, the right column and its rail.
def mindmap_lines [root: record, cut: int] {
    let kids = ($root | get children)
    let left = (mindmap_side_of $kids 0)
    let right = (mindmap_side_of $kids 1)
    let left_boxes = (mindmap_stack $left $cut 4)
    let right_boxes = (mindmap_stack $right $cut 4)
    let root_label = (label_cut ($root | get label) $cut)
    let root_w = (mindmap_box_width ($root | get shape) $root_label)
    let lw = (if ($left_boxes | is-empty) { 0 } else { ($left_boxes | get wide | math max) })
    let rw = (if ($right_boxes | is-empty) { 0 } else { ($right_boxes | get wide | math max) })
    let rail_l = (if ($left_boxes | is-empty) { -1 } else { $lw + 1 })
    let root_x = (if ($left_boxes | is-empty) { 0 } else { $lw + 3 })
    let rail_r = (if ($right_boxes | is-empty) { -1 } else { $root_x + $root_w + 1 })
    let right_x = (if ($right_boxes | is-empty) { 0 } else { $rail_r + 2 })
    let total = (
        if not ($right_boxes | is-empty) { $right_x + $rw }
        else if not ($left_boxes | is-empty) { $root_x + $root_w }
        else { $root_w }
    )
    let tall = ([($left_boxes | length) ($right_boxes | length)] | math max)
    let height = (if $tall == 0 { 3 } else { 4 + (3 * $tall) })
    mut grid = (grid_new $height $total)
    $grid = (flow_box $grid $root_x 0 $root_w $root_label ($root | get shape) false $total)
    for box in $left_boxes {
        $grid = (flow_box $grid 0 ($box | get top) ($box | get wide) ($box | get label) ($box | get shape) false $total)
    }
    for box in $right_boxes {
        $grid = (flow_box $grid $right_x ($box | get top) ($box | get wide) ($box | get label) ($box | get shape) false $total)
    }
    if not ($left_boxes | is-empty) {
        $grid = (mindmap_rail $grid $left_boxes $rail_l $root_x 0 true)
    }
    if not ($right_boxes | is-empty) {
        $grid = (mindmap_rail $grid $right_boxes $rail_r ($root_x + $root_w - 1) $right_x false)
    }
    $grid | each { |row| $row | str join "" | str trim --right }
}

# Whether every line of a drawing fits the card after its trailing blanks drop.
def mindmap_lines_fit [lines: list, width: int] {
    $lines | all { |row| ($row | str trim --right | str length -g) <= $width }
}

# The card for a mindmap block: the label budget shrunk until the drawing fits the card,
# every line then held to the width, and the verbatim source for a block this renderer
# does not accept — the parse throws at the line it rejects.
export def render_mindmap [content: string, width: int] {
    let parsed = (try { parse_mindmap $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let root = ($parsed | to json --raw | from json)
    mut cut = (mindmap_longest $root)
    mut lines = (mindmap_lines $root $cut)
    while (not (mindmap_lines_fit $lines $width)) and $cut > 1 {
        $cut = $cut - 1
        $lines = (mindmap_lines $root $cut)
    }
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
