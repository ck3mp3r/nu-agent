# ─── layered layout ───────────────────────────────────────────────────────────

# The narrowest box body: a one-cell label still reads as a box, not a stub.
export const FLOW_BODY_MIN: int = 3

# The cells two boxes in a layer keep between them, and the room two columns of a
# horizontal layout leave by default: the width ladder lowers that floor and a
# label crossing the gutter may widen it.
export const FLOW_GUTTER: int = 2

# A blank grid: one row per line, one cell per character column.
export def grid_new [height: int, width: int] {
    (
        0..<($height)
        | each { |_| (0..<($width) | each { |_| " " }) }
        | to json --raw
        | from json
    )
}

# One cell of the grid, at (x, y).
export def grid_put [grid: list, x: int, y: int, ch: string] {
    $grid | update $y { |row| $row | update $x $ch }
}

# A cell of a connector row: the four arms an edge may leave it by, and the style
# the arms holding it carry. A cell no solid arm touches draws its straight run
# dashed, a cell any thick arm touches draws the double-line family, and a cell both
# a thick and a solid arm touch draws thick: thick outranks solid, which outranks
# dashed.
export def flow_arms_new [size: int] {
    (
        0..<($size)
        | each { |_| {l: false, r: false, u: false, d: false, solid: false, thick: false} }
        | to json --raw
        | from json
    )
}

export def flow_arms_set [arms: list, at: int, arm: string, dashed: bool, thick: bool = false] {
    $arms | update $at { |cell|
        let held = ($cell | update $arm true)
        let solid = (($cell | get solid) or (not $dashed))
        let bold = (($cell | get thick) or $thick)
        $held | update solid $solid | update thick $bold
    }
}

# The line glyph carrying exactly the given arms. `""` answers a cell no edge
# touches, so an untouched cell keeps its blank.
export def flow_join [cell] {
    let l = ($cell | get l)
    let r = ($cell | get r)
    let u = ($cell | get u)
    let d = ($cell | get d)
    if $l and $r {
        if $u and $d { "┼" } else if $u { "┴" } else if $d { "┬" } else { "─" }
    } else if $l {
        if $u and $d { "┤" } else if $u { "┘" } else if $d { "┐" } else { "─" }
    } else if $r {
        if $u and $d { "├" } else if $u { "└" } else if $d { "┌" } else { "─" }
    } else if $u or $d {
        "│"
    } else {
        ""
    }
}

# The double-line form of a glyph: the thick-link family, which maps one-to-one
# onto the glyphs `flow_join` answers with. A glyph with no double form answers
# itself.
export def flow_thick [ch: string] {
    match $ch {
        "─" => "═"
        "│" => "║"
        "┌" => "╔"
        "┐" => "╗"
        "└" => "╚"
        "┘" => "╝"
        "├" => "╠"
        "┤" => "╣"
        "┬" => "╦"
        "┴" => "╩"
        "┼" => "╬"
        _ => $ch
    }
}

# The dashed form of a straight run glyph: `┄` across and `┆` down. A corner or a
# junction has no dashed form — box drawing has no dashed elbow — so it answers
# the glyph it was given and stays solid.
export def flow_dash [ch: string] {
    match $ch {
        "─" => "┄"
        "│" => "┆"
        _ => $ch
    }
}

# The precedence a drawn cell carries: the double-line family outranks a plain
# line, which outranks a dashed one, and a cell holding no line ranks lowest, so
# any ink paints it. The shared-cell rule compares two of these ranks, so a cell
# resolves by family instead of by the order its inks arrived.
export def flow_ink_rank [ch: string] {
    if $ch == " " { return 0 }
    if $ch in ["┄" "┆"] { return 1 }
    if $ch in ["═" "║" "╔" "╗" "╚" "╝" "╠" "╣" "╦" "╩" "╬"] { return 3 }
    2
}

# The glyph a connector cell draws: its arms joined, in the style the arms hold —
# the double-line family when any thick arm touches the cell, the dashed form when
# no solid arm does, and the plain glyph otherwise. A cell holding no arms draws
# nothing either way.
export def flow_styled [cell] {
    let glyph = (flow_join $cell)
    if ($cell | get -o thick | default false) { return (flow_thick $glyph) }
    if ($cell | get -o solid | default true) { return $glyph }
    flow_dash $glyph
}

# The glyph one end of an edge draws: a circle end names `o` and a cross end names
# `x`, and every other end draws the arrowhead the layout would have drawn there.
# An end glyph is a solid cell, so an edge's dotted style never changes it.
export def flow_end_glyph [end: string, arrow: string] {
    match $end {
        "circle" => "o"
        "cross" => "x"
        _ => $arrow
    }
}

# The arms a rail's cell carries, laid over whatever an earlier rail reserved
# there: two rails meeting in one cell draw one junction, instead of the later
# erasing the earlier and leaving a line that ends nowhere. The reservation is the
# record, never the painted cell, so one rail never reroutes another. A cell a
# solid rail holds stays solid for every rail that meets it there, and a cell a
# thick rail holds draws the double-line family: thick outranks solid, which
# outranks dashed.
export def rail_own [owned: list, at: int, row: int, l: bool, r: bool, u: bool, d: bool, dashed: bool, thick: bool = false] {
    let held = (
        $owned
        | enumerate
        | where { |one| ($one | get item | get at) == $at and ($one | get item | get row) == $row }
    )
    if ($held | is-empty) {
        return (
            $owned
            | append {at: $at, row: $row, l: $l, r: $r, u: $u, d: $d, solid: (not $dashed), thick: $thick}
        )
    }
    let index = ($held | first | get index)
    $owned | update $index { |cell|
        {
            at: $at
            row: $row
            l: (($cell | get l) or $l)
            r: (($cell | get r) or $r)
            u: (($cell | get u) or $u)
            d: (($cell | get d) or $d)
            solid: (($cell | get solid) or (not $dashed))
            thick: (($cell | get thick) or $thick)
        }
    }
}

# The glyph the arms reserved at a cell draw: every arm recorded there, joined, in
# the style the rails holding the cell give it.
export def rail_glyph [owned: list, at: int, row: int] {
    let held = ($owned | where { |one| ($one | get at) == $at and ($one | get row) == $row })
    flow_styled ($held | first)
}

# The same cell, seen in the mirror. A layout that flows left to right answers a
# right-to-left one by flipping where each glyph lands, not by flipping the text.
def flow_hflip [ch: string] {
    match $ch {
        "┌" => "┐"
        "┐" => "┌"
        "└" => "┘"
        "┘" => "└"
        "╭" => "╮"
        "╮" => "╭"
        "╰" => "╯"
        "╯" => "╰"
        "╱" => "╲"
        "╲" => "╱"
        "├" => "┤"
        "┤" => "├"
        "╔" => "╗"
        "╗" => "╔"
        "╚" => "╝"
        "╝" => "╚"
        "╠" => "╣"
        "╣" => "╠"
        "▶" => "◀"
        "◀" => "▶"
        _ => $ch
    }
}

# The same cell, seen from below: what turns a top-to-bottom layout into the
# bottom-to-top one. A curved corner turns with the rest, so a stadium's top wall
# reads its own shape from the other side, and the bar junctions swap ends.
export def flow_vflip [ch: string] {
    match $ch {
        "┌" => "└"
        "└" => "┌"
        "┐" => "┘"
        "┘" => "┐"
        "╭" => "╰"
        "╰" => "╭"
        "╮" => "╯"
        "╯" => "╮"
        "╱" => "╲"
        "╲" => "╱"
        "╔" => "╚"
        "╚" => "╔"
        "╗" => "╝"
        "╝" => "╗"
        "▼" => "▲"
        "▲" => "▼"
        "┬" => "┴"
        "┴" => "┬"
        "╦" => "╩"
        "╩" => "╦"
        _ => $ch
    }
}

# One cell of a horizontal layout, placed and oriented for the direction.
export def flow_put [grid: list, x: int, y: int, ch: string, flip: bool, full: int] {
    let at = (if $flip { $full - 1 - $x } else { $x })
    let glyph = (if $flip { flow_hflip $ch } else { $ch })
    grid_put $grid $at $y $glyph
}

# One cell of a straight run, placed and oriented for the direction: the styled
# glyph for a dotted or a thick edge, laid over the cell by the shared-cell rule.
# The run resolves by family, never by the order its edges arrive: an incoming
# thick edge paints over a plain or a dashed run, a plain edge paints over a dashed
# one, and no edge paints over a cell the double-line family already holds. A cell
# holding no line at all takes any ink. An arm cell's junction is decided by the
# arms themselves (see `flow_styled`), so only a cell no junction holds is written
# here.
export def flow_run_put [grid: list, x: int, y: int, ch: string, dashed: bool, flip: bool, full: int, thick: bool = false] {
    let ink = (
        if $thick { flow_thick $ch } else if $dashed { flow_dash $ch } else { $ch }
    )
    let at = (if $flip { $full - 1 - $x } else { $x })
    let held = ($grid | get -o $y | default [] | get -o $at | default " ")
    if (flow_ink_rank $held) > (flow_ink_rank $ink) { return $grid }
    flow_put $grid $x $y $ink $flip $full
}

# The joint a connector carves in its source's bottom border: `┬` for a line that
# stays single, `╦` for a thick one. A cell an earlier edge already carved keeps
# the family it holds, so a solid edge arriving later never downgrades a thick
# joint: thick outranks solid.
export def flow_carve_put [grid: list, x: int, y: int, thick: bool] {
    let held = ($grid | get -o $y | default [] | get -o $x | default " ")
    if $held == "╦" { return $grid }
    grid_put $grid $x $y (if $thick { "╦" } else { "┬" })
}

# A run of readable text, mirrored in place rather than reversed, so a box label
# stays a label in a mirrored layout.
export def flow_text [grid: list, text: string, x: int, y: int, flip: bool, full: int] {
    let span = ($text | str length -g)
    let start = (if $flip { $full - $x - $span } else { $x })
    mut out = $grid
    for index in 0..<$span {
        $out = (grid_put $out ($start + $index) $y ($text | str substring -g ($index)..($index)))
    }
    $out
}

# The cell a box's arrows leave from: the middle of its width.
export def flow_center [left: int, span: int] {
    $left + ((($span - 1) / 2) | math floor | into int)
}

# The border glyphs a node's shape draws: its four corners, the bar it stands
# inside each wall, and the point it carries in a wall. A shape with no bar and no
# point of its own leaves both empty. Every other shape — the square, the round and
# the curly brackets, and a node no bracket shaped — draws the square box the
# family has always drawn.
def flow_shape_glyphs [shape: string] {
    match $shape {
        "stadium" => {top_left: "╭", top_right: "╮", bottom_left: "╰", bottom_right: "╯", bar: "", point: ""}
        "cylinder" => {top_left: "╭", top_right: "╮", bottom_left: "└", bottom_right: "┘", bar: "", point: ""}
        "subroutine" => {top_left: "┌", top_right: "┐", bottom_left: "└", bottom_right: "┘", bar: "│", point: ""}
        "hexagon" => {top_left: "╱", top_right: "╲", bottom_left: "╲", bottom_right: "╱", bar: "", point: ""}
        "parallelogram-r" => {top_left: "╱", top_right: "╱", bottom_left: "╱", bottom_right: "╱", bar: "", point: ""}
        "parallelogram-l" => {top_left: "╲", top_right: "╲", bottom_left: "╲", bottom_right: "╲", bar: "", point: ""}
        "trapezoid-l" => {top_left: "╱", top_right: "╲", bottom_left: "╰", bottom_right: "╯", bar: "", point: ""}
        "trapezoid-r" => {top_left: "╭", top_right: "╮", bottom_left: "╲", bottom_right: "╱", bar: "", point: ""}
        "asym" => {top_left: "┌", top_right: "┐", bottom_left: "└", bottom_right: "┘", bar: "", point: "▶"}
        _ => {top_left: "┌", top_right: "┐", bottom_left: "└", bottom_right: "┘", bar: "", point: ""}
    }
}

# The cells a shape spends past its label and the two walls: a subroutine stands a
# bar inside each wall and an asymmetric box carries a point of its own, so each of
# them is two cells wider than a shape that carries the label alone.
export def flow_shape_extra [shape: string] {
    if $shape in ["subroutine" "asym"] { 2 } else { 0 }
}

# The cells a bar spans: a state diagram's `<<fork>>` and `<<join>>` annotations
# draw one row of this width where a box would stand.
export const FLOW_BAR_SPAN: int = 5

# One bar: the single double-line run a `<<fork>>` or `<<join>>` annotation draws in
# place of a box. The row carries no text: a transition meets the run itself, so the
# layout writes the junction where the line leaves or lands.
export def flow_bar [grid: list, left: int, top: int, span: int, flip: bool, full: int] {
    mut out = $grid
    for at in 0..<$span {
        $out = (flow_put $out ($left + $at) $top "═" $flip $full)
    }
    $out
}

# One box: a top border, the label row, and a bottom border, drawn in the glyph
# family its shape names. Every box in a layer is the same height, so the arrows
# between layers line up. A subroutine stands a bar one cell inside each wall,
# joined to the borders above and below it, and its label starts one cell further
# in than the other shapes' does. An asymmetric box carries its shape's point in
# the label row, one cell inside the right wall, and the two cells it spends there
# keep the label a cell clear of it.
export def flow_box [grid: list, left: int, top: int, span: int, label: string, shape: string, flip: bool, full: int] {
    let glyphs = (flow_shape_glyphs $shape)
    let bar = ($glyphs | get bar)
    let last = ($left + $span - 1)
    mut out = $grid
    for at in 1..<($span - 1) {
        $out = (flow_put $out ($left + $at) $top "─" $flip $full)
        $out = (flow_put $out ($left + $at) ($top + 2) "─" $flip $full)
    }
    $out = (flow_put $out $left $top ($glyphs | get top_left) $flip $full)
    $out = (flow_put $out $last $top ($glyphs | get top_right) $flip $full)
    $out = (flow_put $out $left ($top + 1) "│" $flip $full)
    $out = (flow_put $out $last ($top + 1) "│" $flip $full)
    $out = (flow_put $out $left ($top + 2) ($glyphs | get bottom_left) $flip $full)
    $out = (flow_put $out $last ($top + 2) ($glyphs | get bottom_right) $flip $full)
    if $bar != "" {
        for at in [($left + 1) ($last - 1)] {
            $out = (flow_put $out $at $top "┬" $flip $full)
            $out = (flow_put $out $at ($top + 1) $bar $flip $full)
            $out = (flow_put $out $at ($top + 2) "┴" $flip $full)
        }
    }
    let point = ($glyphs | get point)
    if $point != "" {
        $out = (flow_put $out ($last - 2) ($top + 1) $point $flip $full)
    }
    let label_at = (if $bar == "" { $left + 2 } else { $left + 3 })
    flow_text $out $label $label_at ($top + 1) $flip $full
}
