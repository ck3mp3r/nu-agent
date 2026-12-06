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

# A cell of a connector row: the four arms an edge may leave it by.
export def flow_arms_new [size: int] {
    (
        0..<($size)
        | each { |_| {l: false, r: false, u: false, d: false} }
        | to json --raw
        | from json
    )
}

export def flow_arms_set [arms: list, at: int, arm: string] {
    $arms | update $at { |cell| $cell | update $arm true }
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

# The arms a rail's cell carries, laid over whatever an earlier rail reserved
# there: two rails meeting in one cell draw one junction, instead of the later
# erasing the earlier and leaving a line that ends nowhere. The reservation is the
# record, never the painted cell, so one rail never reroutes another.
export def rail_own [owned: list, at: int, row: int, l: bool, r: bool, u: bool, d: bool] {
    let held = (
        $owned
        | enumerate
        | where { |one| ($one | get item | get at) == $at and ($one | get item | get row) == $row }
    )
    if ($held | is-empty) {
        return ($owned | append {at: $at, row: $row, l: $l, r: $r, u: $u, d: $d})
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
        }
    }
}

# The glyph the arms reserved at a cell draw: every arm recorded there, joined.
export def rail_glyph [owned: list, at: int, row: int] {
    let held = ($owned | where { |one| ($one | get at) == $at and ($one | get row) == $row })
    flow_join ($held | first)
}

# The same cell, seen in the mirror. A layout that flows left to right answers a
# right-to-left one by flipping where each glyph lands, not by flipping the text.
def flow_hflip [ch: string] {
    match $ch {
        "┌" => "┐"
        "┐" => "┌"
        "└" => "┘"
        "┘" => "└"
        "├" => "┤"
        "┤" => "├"
        "▶" => "◀"
        "◀" => "▶"
        _ => $ch
    }
}

# The same cell, seen from below: what turns a top-to-bottom layout into the
# bottom-to-top one.
export def flow_vflip [ch: string] {
    match $ch {
        "┌" => "└"
        "└" => "┌"
        "┐" => "┘"
        "┘" => "┐"
        "▼" => "▲"
        "▲" => "▼"
        _ => $ch
    }
}

# One cell of a horizontal layout, placed and oriented for the direction.
export def flow_put [grid: list, x: int, y: int, ch: string, flip: bool, full: int] {
    let at = (if $flip { $full - 1 - $x } else { $x })
    let glyph = (if $flip { flow_hflip $ch } else { $ch })
    grid_put $grid $at $y $glyph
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

# One box: a labelled top border, the label row, and a bottom border. Every box
# in a layer is the same height, so the arrows between layers line up.
export def flow_box [grid: list, left: int, top: int, span: int, label: string, flip: bool, full: int] {
    mut out = $grid
    for at in 1..<($span - 1) {
        $out = (flow_put $out ($left + $at) $top "─" $flip $full)
        $out = (flow_put $out ($left + $at) ($top + 2) "─" $flip $full)
    }
    let last = ($left + $span - 1)
    $out = (flow_put $out $left $top "┌" $flip $full)
    $out = (flow_put $out $last $top "┐" $flip $full)
    $out = (flow_put $out $left ($top + 1) "│" $flip $full)
    $out = (flow_put $out $last ($top + 1) "│" $flip $full)
    $out = (flow_put $out $left ($top + 2) "└" $flip $full)
    $out = (flow_put $out $last ($top + 2) "┘" $flip $full)
    flow_text $out $label ($left + 2) ($top + 1) $flip $full
}
