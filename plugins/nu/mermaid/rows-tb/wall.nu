use ../draw.nu *
use rail.nu *

# The column a state card's connector leaves its box at. The chain convention drops
# the vertical from the box's own center; a column that falls past the target's top
# wall comes back onto the wall, so the head always stands over the wall it points
# at.
export def flow_chain_drop [source: int, left: int, span: int] {
    [([$left $source] | math max) ($left + $span - 1)] | math min
}

# Whether a connector's descent finds every cell of its column blank: the rows a
# band leaves between a box and the elbow carry that band's note rows, and a note's
# text is not the connector's to cut.
def flow_drop_clear [grid: list, x: int, from: int, to: int] {
    for row in $from..<$to {
        if ($grid | get -o $row | default [] | get -o $x | default " ") != " " { return false }
    }
    true
}

# The column a connector descends in: the chain drop while the cells under it are
# blank, and otherwise the cell nearest it along the target's top wall that is. A
# band's note row stands between the boxes and the elbow, so a drop that would land
# on a note's text comes back to the blank the band left beside it. A wall with no
# blank column keeps the chain drop.
export def flow_drop_pick [grid: list, drop: int, left: int, span: int, from: int, to: int] {
    if (flow_drop_clear $grid $drop $from $to) { return $drop }
    mut best = $drop
    mut kept = -1
    for at in $left..<($left + $span) {
        if not (flow_drop_clear $grid $at $from $to) { continue }
        let gap = ([($at - $drop) ($drop - $at)] | math max)
        if $kept < 0 or $gap < $kept {
            $best = $at
            $kept = $gap
        }
    }
    $best
}

# One container's box: a titled top wall, the card its members drew between the
# walls with a cell of padding, and a bottom wall.
export def flow_container_box [grid: list, left: int, top: int, span: int, title: string, card: list, full: int] {
    let inner = ($span - 4)
    let used = (($title | str length -g) + 5)
    let top_row = ("┌─ " + $title + " " + (flow_repeat "─" ($span - $used)) + "┐")
    mut out = (flow_text $grid $top_row $left $top false $full)
    mut row = ($top + 1)
    for line in $card {
        let room = ($inner - ($line | str length -g))
        $out = (flow_text $out ("│ " + $line + (flow_repeat " " $room) + " │") $left $row false $full)
        $row = $row + 1
    }
    let bottom = ("└" + (flow_repeat "─" ($span - 2)) + "┘")
    flow_text $out $bottom $left ($top + ($card | length) + 1) false $full
}
