# The block family's draw: the grid its placed items fill, every box painted by the
# flowchart's box painter, every composite walled around its children, and the
# straight connectors between boxes that share a row or a column.
use ../core.nu *
use ../draw.nu *

const BLOCK_GAP = 2

# The longest label or composite title a scope tree carries.
def block_longest [items: list] {
    mut longest = 0
    for item in $items {
        let kind = ($item | get kind)
        if $kind == "block" {
            $longest = ([$longest (($item | get label) | str length -g)] | math max)
        } else if $kind == "composite" {
            $longest = ([$longest (($item | get title) | str length -g) (block_longest ($item | get items))] | math max)
        }
    }
    $longest
}

# How wide the bands one box spans are: the bands themselves and the gutter between
# them.
def block_span_width [bands: list, col: int, span: int] {
    let held = ($bands | skip $col | take $span | math sum)
    $held + ($BLOCK_GAP * ($span - 1))
}

# The x each column band starts at: every band carries its own width and the gutter
# after it.
def block_band_xs [bands: list] {
    mut xs = []
    mut at = 0
    for wide in $bands {
        $xs = ($xs | append $at)
        $at = $at + $wide + $BLOCK_GAP
    }
    $xs
}

# The width a box, a `space` or a composite takes: the label its bracket names and
# the two walls around it, a composite the wider of its own children and its title.
def block_item_shape [item: record, cut: int] {
    if ($item | get kind) == "composite" {
        let inner = (block_scope_draw ($item | get items) ($item | get edges) $cut)
        let title = (label_cut ($item | get title) $cut)
        let inner_width = (($inner | each { |row| $row | str length -g } | append 0) | math max)
        let wide = ([($inner_width + 4) (($title | str length -g) + 5)] | math max)
        let tall = ([((($inner | length) + 2)) 3] | math max)
        return {wide: $wide, tall: $tall, lines: $inner, title: $title}
    }
    if ($item | get kind) == "space" {
        return {wide: 3, tall: 3, lines: [], title: ""}
    }
    let label = (label_cut ($item | get label) $cut)
    let wide = ([5 ((($label | str length -g) + 4 + (flow_shape_extra ($item | get shape))))] | math max)
    {wide: $wide, tall: 3, lines: [], title: $label}
}

# A composite's walls: its top and bottom border, its two sides, and the title the
# top border carries, the way the flowchart's container walls draw them.
def block_wall [grid: list, x: int, y: int, wide: int, tall: int, title: string, full: int] {
    mut out = $grid
    for at in 1..<($wide - 1) {
        $out = (grid_put $out ($x + $at) $y "─")
        $out = (grid_put $out ($x + $at) ($y + $tall - 1) "─")
    }
    for at in 1..<($tall - 1) {
        $out = (grid_put $out $x ($y + $at) "│")
        $out = (grid_put $out ($x + $wide - 1) ($y + $at) "│")
    }
    $out = (grid_put $out $x $y "┌")
    $out = (grid_put $out ($x + $wide - 1) $y "┐")
    $out = (grid_put $out $x ($y + $tall - 1) "└")
    $out = (grid_put $out ($x + $wide - 1) ($y + $tall - 1) "┘")
    if $title != "" {
        $out = (flow_text $out (" " + $title + " ") ($x + 2) $y false $full)
    }
    $out
}

# The one-bend elbow between two boxes that share neither a row nor a column: the run
# leaves its source box's border at the box centre, drops (or climbs) to the gap row
# beside the target box, turns there and runs across to the target's centre, where
# the head lands on the target's border. The bend reads its corner off the side the
# target stands on, the way the flow joint glyphs turn a run.
def block_elbow [grid: list, from: record, to: record, sx: int, tx: int] {
    mut out = $grid
    let down = (($to | get item | get row) > ($from | get item | get row))
    let right = ($tx > $sx)
    let lo = (([$sx $tx] | math min) + 1)
    let hi = (([$sx $tx] | math max) - 1)
    let turn = (if $down { ($to | get y) - 1 } else { ($to | get y) + 3 })
    if $down {
        $out = (grid_put $out $sx (($from | get y) + 2) "┬")
        for at in (($from | get y) + 3)..<$turn {
            $out = (grid_put $out $sx $at "│")
        }
        $out = (grid_put $out $sx $turn (if $right { "└" } else { "┘" }))
    } else {
        $out = (grid_put $out $sx ($from | get y) "┴")
        for at in ($turn + 1)..<($from | get y) {
            $out = (grid_put $out $sx $at "│")
        }
        $out = (grid_put $out $sx $turn (if $right { "┌" } else { "┐" }))
    }
    for at in $lo..=$hi {
        $out = (grid_put $out $at $turn "─")
    }
    grid_put $out $tx $turn (if $down { "▼" } else { "▲" })
}

# One connector drawn: a straight run between the two boxes, its head at the end
# the edge names. Boxes that share a row join across the gutter between them; boxes
# that share their centre join down the rows between them; boxes that share neither
# join by the elbow, the way the flowchart path bends a run between layers.
def block_connect [grid: list, placed: list, edge: record] {
    let from = ($placed | where { |one| ($one | get item | get id) == ($edge | get from) } | first)
    let to = ($placed | where { |one| ($one | get item | get id) == ($edge | get to) } | first)
    if ($from | get x) == ($to | get x) and ($from | get y) == ($to | get y) { return $grid }
    let from_row = ($from | get item | get row)
    let to_row = ($to | get item | get row)
    mut out = $grid
    if $from_row == $to_row {
        let y = (($from | get y) + 1)
        let left = (if ($from | get x) < ($to | get x) { $from } else { $to })
        let right = (if ($from | get x) < ($to | get x) { $to } else { $from })
        let start = (($left | get x) + ($left | get wide))
        let end = (($right | get x) - 1)
        if $start > $end { return $out }
        for at in $start..=$end {
            let aimed = (
                if ($edge | get to) == ($right | get item | get id) {
                    if $at == $end { "▶" } else { "─" }
                } else {
                    if $at == $start { "◀" } else { "─" }
                }
            )
            $out = (grid_put $out $at $y $aimed)
        }
        return $out
    }
    let upper = (if $from_row < $to_row { $from } else { $to })
    let lower = (if $from_row < $to_row { $to } else { $from })
    let x = (flow_center ($upper | get x) ($upper | get wide))
    let ahead = (flow_center ($to | get x) ($to | get wide))
    let mine = (flow_center ($from | get x) ($from | get wide))
    if $mine != $ahead {
        return (block_elbow $grid $from $to $mine $ahead)
    }
    let top = (($upper | get y) + 2)
    let bottom = ($lower | get y)
    $out = (grid_put $out $x $top "┬")
    for at in ($top + 1)..<($bottom) {
        $out = (grid_put $out $x $at "│")
    }
    if ($edge | get to) == ($lower | get item | get id) {
        $out = (grid_put $out $x ($bottom - 1) "▼")
    } else {
        $out = (grid_put $out $x ($top + 1) "▲")
    }
    $out
}

# One scope's grid drawn: the bands its items fill, every box and composite painted
# at its band, every connector drawn between them, and the rows answered as text
# lines with the trailing blanks dropped. The bands run only as far as the last one
# an item holds, so a `columns` line wider than the block uses costs no allocation.
def block_scope_draw [items: list, edges: list, cut: int] {
    if ($items | is-empty) { return [] }
    let count = ($items | length)
    let shapes = ($items | each { |item| block_item_shape $item $cut })
    let naturals = ($shapes | each { |one| $one | get wide })
    let heights = ($shapes | each { |one| $one | get tall })
    let used = (($items | each { |one| ($one | get col) + ($one | get span) }) | append 1 | math max)
    mut bands = (0..<$used | each { |_| 0 })
    for index in 0..<$count {
        let item = ($items | get $index)
        if ($item | get span) == 1 {
            $bands = ($bands | update ($item | get col) { |wide| [$wide ($naturals | get $index)] | math max })
        }
    }
    for index in 0..<$count {
        let item = ($items | get $index)
        let span = ($item | get span)
        if $span > 1 {
            let have = (block_span_width $bands ($item | get col) $span)
            let need = (($naturals | get $index) - $have)
            if $need > 0 {
                $bands = ($bands | update (($item | get col) + $span - 1) { |wide| $wide + $need })
            }
        }
    }
    let bands = $bands
    let widths = (
        0..<$count
        | each { |index|
            let item = ($items | get $index)
            [($naturals | get $index) (block_span_width $bands ($item | get col) ($item | get span))] | math max
        }
    )
    let xs = (block_band_xs $bands)
    let grid_width = (
        0..<$count
        | each { |index| ($xs | get ($items | get $index | get col)) + ($widths | get $index) }
        | append 1
        | math max
    )
    let row_count = ((($items | get row) | math max) + 1)
    mut tops = []
    mut at = 0
    for row in 0..<$row_count {
        let tall = (
            $items
            | enumerate
            | where { |one| ($one | get item | get row) == $row }
            | each { |one| $heights | get ($one | get index) }
            | append 0
            | math max
        )
        $tops = ($tops | append $at)
        $at = $at + $tall + 1
    }
    let grid_height = (if $at > 1 { $at - 1 } else { 1 })
    let tops = $tops
    let placed = (
        0..<$count
        | each { |index|
            let item = ($items | get $index)
            {
                item: $item
                x: ($xs | get ($item | get col))
                y: ($tops | get ($item | get row))
                wide: ($widths | get $index)
                tall: ($heights | get $index)
                shape: ($shapes | get $index)
            }
        }
    )
    mut grid = (grid_new $grid_height $grid_width)
    for part in $placed {
        let item = ($part | get item)
        let shape = ($part | get shape)
        if ($item | get kind) == "block" {
            $grid = (
                flow_box $grid ($part | get x) ($part | get y) ($part | get wide) ($shape | get title) ($item | get shape) false $grid_width
            )
        } else if ($item | get kind) == "composite" {
            $grid = (
                block_wall $grid ($part | get x) ($part | get y) ($part | get wide) ($part | get tall) ($shape | get title) $grid_width
            )
            mut at = (($part | get y) + 1)
            for line in ($shape | get lines) {
                $grid = (flow_text $grid $line (($part | get x) + 2) $at false $grid_width)
                $at = $at + 1
            }
        }
    }
    for edge in $edges {
        $grid = (block_connect $grid $placed $edge)
    }
    $grid | each { |row| $row | str join "" | str trim --right }
}

# Whether every line of a drawing fits the card after its trailing blanks drop.
def block_lines_fit [lines: list, width: int] {
    $lines | all { |row| ($row | str trim --right | str length -g) <= $width }
}

# One card line as it prints: the trailing blanks dropped, and the line cut to the
# card's width when the tightest drawing still stands wider than the card.
def block_line_fit [line: string, width: int] {
    if $width < 1 { return "" }
    let drawn = ($line | str trim --right)
    if ($drawn | str length -g) <= $width { return $drawn }
    ($drawn | str substring -g 0..<($width)) | str trim --right
}

# The card for a block block: the grid its `columns` line names, its labels cut to
# the budget the card's width can keep, and the verbatim source for a block this
# renderer does not accept — the parse throws at the line it rejects.
export def render_block [content: string, width: int] {
    let parsed = (try { parse_block $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let scope = ($parsed | to json --raw | from json)
    let items = ($scope | get items)
    let edges = ($scope | get edges)
    mut cut = (block_longest $items)
    mut lines = (block_scope_draw $items $edges $cut)
    while (not (block_lines_fit $lines $width)) and $cut > 1 {
        $cut = $cut - 1
        $lines = (block_scope_draw $items $edges $cut)
    }
    $lines | each { |row| block_line_fit $row $width } | str join "\n"
}
