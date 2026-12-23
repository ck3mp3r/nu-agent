use layout.nu *
use draw.nu *

# The row a gutter label takes: the row above the row its arrowhead lands in, the
# nearest free row above or below that when another label or a head row holds it,
# and the first row past the picture when the boxes have none left. `past` starts
# at the card's own row count and is stepped once per label placed there, so the
# answer is never a row already held.
def label_row [prefer: int, filled: list, tall: int, past: int] {
    if $prefer not-in $filled { return $prefer }
    mut row = ($prefer - 1)
    while $row >= 0 {
        if $row not-in $filled { return $row }
        $row = $row - 1
    }
    $row = ($prefer + 1)
    while $row < $tall {
        if $row not-in $filled { return $row }
        $row = $row + 1
    }
    $past
}

# One gutter's label rows, in edge order: `rows` answers -1 for an edge that
# carries no label. Every crossing edge lands a head on its target's row, so all of
# those rows are held before the first label is placed and no label can overwrite a
# dash run. A gutter whose labels outnumber the rows the boxes leave free answers
# rows past `floor`, and `grow` is how many the card has to grow to hold them.
def gutter_label_rows [edges: list, layer: record, mid_of: record, index: int, tall: int, floor: int] {
    let count = ($edges | length)
    mut filled = []
    mut wants = []
    for at in 0..<$count {
        let edge = ($edges | get $at)
        if ($layer | get -o ($edge | get from)) != $index { continue }
        if ($layer | get -o ($edge | get to)) != ($index + 1) { continue }
        let stop = ($mid_of | get ($edge | get to))
        $filled = ($filled | append $stop)
        if ($edge | get label) != "" {
            $wants = ($wants | append {at: $at, prefer: ($stop - 1)})
        }
    }
    mut rows = (0..<$count | each { |_| -1 })
    mut past = $floor
    for want in $wants {
        let row = (label_row ($want | get prefer) $filled $tall $past)
        $filled = ($filled | append $row)
        $rows = ($rows | update ($want | get at) $row)
        if $row >= $past { $past = ($row + 1) }
    }
    {rows: $rows, grow: ($past - $floor)}
}

# A rail's dash run from `from` up to `to` on `row`: every cell joins the
# reservation and draws the arms both rails there hold, so a run crossing an
# earlier rail's vertical reads as one junction rather than as a dash laid over
# it.
def rail_run [grid: list, owned: list, from: int, to: int, row: int, flip: bool, full: int, dashed: bool, thick: bool = false] {
    mut out = $grid
    mut cells = $owned
    for at in $from..<$to {
        $cells = (rail_own $cells $at $row true true false false $dashed $thick)
        $out = (flow_put $out $at $row (rail_glyph $cells $at $row) $flip $full)
    }
    {grid: $out, owned: $cells}
}

# One container's slot in a horizontal layout: the titled top wall, the card its
# members drew between the walls, and the bottom wall. The corners are placed
# through the mirror, so a right-to-left card draws the slot the other way round,
# and the card's own lines keep their reading order.
def flow_container_slot [grid: list, left: int, top: int, span: int, title: string, card: list, flip: bool, full: int] {
    let last = ($left + $span - 1)
    let bottom = ($top + ($card | length) + 1)
    mut out = $grid
    for at in 1..<($span - 1) {
        $out = (flow_put $out ($left + $at) $top "─" $flip $full)
        $out = (flow_put $out ($left + $at) $bottom "─" $flip $full)
    }
    $out = (flow_put $out $left $top "┌" $flip $full)
    $out = (flow_put $out $last $top "┐" $flip $full)
    $out = (flow_put $out $left $bottom "└" $flip $full)
    $out = (flow_put $out $last $bottom "┘" $flip $full)
    $out = (flow_text $out ("─ " + $title + " ") ($left + 1) $top $flip $full)
    for row in ($top + 1)..<$bottom {
        $out = (flow_put $out $left $row "│" $flip $full)
        $out = (flow_put $out $last $row "│" $flip $full)
    }
    mut row = ($top + 1)
    for line in $card {
        $out = (flow_text $out $line ($left + 2) $row $flip $full)
        $row = $row + 1
    }
    $out
}

# Whether an edge names a container. A container is a wall box to the rails: a
# rank-skip edge that touches one is a wall connection, never a run, so it
# reserves no channel and is left out of the card rather than routed through the
# chrome a wall box stands in.
def wall_edge [cluster_of: record, edge: record] {
    let from = ($cluster_of | get -o ($edge | get from))
    let to = ($cluster_of | get -o ($edge | get to))
    ($from != null) or ($to != null)
}

# The card's lines for a horizontal flow. Layers become columns; the gutter
# between two columns holds the arrows that cross it, and an edge that skips a
# column is carried below the boxes on a rail of its own. A container rides its
# column as one slot of its own: the walls and title around the card its members
# drew, as tall as that card and as wide as the column. `gutter` is the channel the
# space between columns keeps — the depth of the run, which a two-cell end at either
# side fills at four — and the floor it keeps: the ladder lowers it before it gives
# up on the horizontal layout.
export def flow_rows_lr [graph: record, flip: bool, gutter: int] {
    let nodes = ($graph | get nodes)
    let edges = ($graph | get edges)
    let names = ($nodes | get name)
    let layer = (flow_layers $names $edges)
    let bands = (flow_columns $names $layer)
    let many = ($bands | length)
    mut label_of = {}
    mut shape_of = {}
    for node in $nodes {
        $label_of = ($label_of | upsert ($node | get name) ($node | get label))
        $shape_of = ($shape_of | upsert ($node | get name) ($node | get -o shape | default ""))
    }

    let clusters = ($graph | get -o clusters | default [])
    mut cluster_of = {}
    for cluster in $clusters {
        $cluster_of = ($cluster_of | upsert ($cluster | get id) $cluster)
    }

    # A box is its label plus a cell of padding either side, and no narrower than
    # the family's floor. A container is one slot of the column: the card its
    # members drew between two walls, or the title wall alone when it holds none.
    mut span_of = {}
    mut height_of = {}
    for node in $nodes {
        let name = ($node | get name)
        let cluster = ($cluster_of | get -o $name)
        if $cluster != null {
            let card = ($cluster | get -o card | default [])
            let inner = (
                if ($card | is-empty) { 0 } else { $card | each { |line| $line | str length -g } | math max }
            )
            let title = ($cluster | get -o title | default $name)
            $span_of = ($span_of | upsert $name ([($inner + 4) (($title | str length -g) + 6)] | math max))
            $height_of = ($height_of | upsert $name (($card | length) + 2))
        } else {
            # A subroutine stands a bar inside each wall and an asymmetric box a
            # point of its own, so each spends two cells more than the shapes that
            # carry the label alone.
            let extra = (flow_shape_extra ($shape_of | get $name))
            let span = (($label_of | get $name) | str length -g) + 2 + $extra
            let body = (if $span > $FLOW_BODY_MIN { $span } else { $FLOW_BODY_MIN })
            $span_of = ($span_of | upsert $name ($body + 2))
            $height_of = ($height_of | upsert $name 3)
        }
    }

    # A column is as wide as its widest box and as tall as its stack of boxes,
    # one blank row between two of them; the columns hang from the same top so the
    # arrows between them stay level. An edge lands on the row the middle of its
    # box occupies, which a container's slot reads from its own height.
    mut widths = []
    mut heights = []
    mut offset_of = {}
    for band in $bands {
        mut widest = 0
        mut at = 0
        for slot in 0..<($band | length) {
            let name = ($band | get $slot)
            let span = ($span_of | get $name)
            if $span > $widest { $widest = $span }
            if $slot > 0 { $at = ($at + ($height_of | get ($band | get ($slot - 1))) + 1) }
            $offset_of = ($offset_of | upsert $name $at)
        }
        $widths = ($widths | append $widest)
        $heights = ($heights | append ($at + ($height_of | get ($band | last))))
    }
    let tall = ($heights | math max)
    mut top_of = {}
    mut mid_of = {}
    for index in 0..<($many) {
        let band = ($bands | get $index)
        let hang = (((($tall - ($heights | get $index)) / 2) | math floor) | into int)
        for name in $band {
            let top = ($hang + ($offset_of | get $name))
            let center = ((($height_of | get $name) / 2) | math floor | into int)
            $top_of = ($top_of | upsert $name $top)
            $mid_of = ($mid_of | upsert $name ($top + $center))
        }
    }

    # An edge label sits above its arrow, so its gutter is as wide as the longest
    # label crossing it plus a cell either side. An unlabelled edge asks for no
    # cell at all, which is what lets the ladder lower the floor. One cell always
    # stays between two boxes whose arrows turn, though: an elbow needs a column
    # to stand in, and a gutter of none has nowhere to put one.
    mut gutters = []
    for index in 0..<($many - 1) {
        mut widest = $gutter
        for edge in $edges {
            if ($layer | get -o ($edge | get from)) != $index { continue }
            if ($layer | get -o ($edge | get to)) != ($index + 1) { continue }
            let label = ($edge | get label)
            if $label != "" {
                let span = ($label | str length -g) + 2
                if $span > $widest { $widest = $span }
            }
            let start = ($mid_of | get ($edge | get from))
            let stop = ($mid_of | get ($edge | get to))
            if $start != $stop and $widest < 1 { $widest = 1 }
        }
        $gutters = ($gutters | append $widest)
    }

    # A rail whose source has another box under it in the same column cannot
    # descend where it stands. It turns out of its column on the free row below the
    # box and descends one cell to the right of the band, so a column of its own
    # stands reserved beside every such source.
    mut extra = []
    for index in 0..<($many) {
        $extra = ($extra | append 0)
    }
    for edge in $edges {
        if (wall_edge $cluster_of $edge) { continue }
        let start = ($layer | get -o ($edge | get from))
        let stop = ($layer | get -o ($edge | get to))
        if $start == null or $stop == null { continue }
        if $stop == ($start + 1) { continue }
        if ($bands | get $start | last) != ($edge | get from) {
            $extra = ($extra | update $start (($extra | get $start) + 1))
        }
    }

    mut lefts = []
    mut x = 0
    for index in 0..<($many - 1) {
        $lefts = ($lefts | append $x)
        $x = $x + ($widths | get $index) + ($extra | get $index) + ($gutters | get $index)
    }
    $lefts = ($lefts | append $x)
    let full = ($x + ($widths | last) + ($extra | last))

    mut rails = 0
    for edge in $edges {
        if (wall_edge $cluster_of $edge) { continue }
        let from = ($layer | get -o ($edge | get from))
        let to = ($layer | get -o ($edge | get to))
        if $from == null or $to == null { continue }
        if $to != ($from + 1) { $rails = $rails + 1 }
    }
    let base = (if $rails > 0 { $tall + $rails + 1 } else { $tall })

    # Labels are placed before the card is cut: a gutter whose labelled edges
    # outnumber the rows the boxes leave free takes rows of its own past the
    # picture, and the card grows to hold them.
    mut gutter_rows = []
    mut grow = 0
    for index in 0..<($many - 1) {
        let chosen = (gutter_label_rows $edges $layer $mid_of $index $tall $base)
        $gutter_rows = ($gutter_rows | append $chosen)
        if ($chosen | get grow) > $grow { $grow = ($chosen | get grow) }
    }
    let height = ($base + $grow)

    mut grid = (grid_new $height $full)
    for index in 0..<($many) {
        let band = ($bands | get $index)
        let left = ($lefts | get $index)
        let span = ($widths | get $index)
        for name in $band {
            let cluster = ($cluster_of | get -o $name)
            if $cluster != null {
                $grid = (
                    flow_container_slot $grid $left ($top_of | get $name) $span (
                        $cluster | get -o title | default $name
                    ) ($cluster | get -o card | default []) $flip $full
                )
            } else {
                $grid = (
                    flow_box $grid $left ($top_of | get $name) $span ($label_of | get $name) (
                        $shape_of | get $name
                    ) $flip $full
                )
            }
        }
    }

    # The gutter between two columns: each edge crossing it arms a cell at its
    # source row, a cell at its target row, and the cells between them. A label of
    # the gutter takes the row picked for it above, which no head row and no other
    # label holds.
    for index in 0..<($many - 1) {
        let first = (($lefts | get $index) + ($widths | get $index) + ($extra | get $index))
        let last = ($first + ($gutters | get $index) - 1)
        let rows = ($gutter_rows | get $index | get rows)
        mut arms = (flow_arms_new $tall)
        mut labels = []
        mut heads = []
        mut origins = []
        for at in 0..<($edges | length) {
            let edge = ($edges | get $at)
            let name = ($edge | get from)
            let to = ($edge | get to)
            if ($layer | get -o $name) != $index { continue }
            if ($layer | get -o $to) != ($index + 1) { continue }
            let start = ($mid_of | get $name)
            let stop = ($mid_of | get $to)
            let dashed = ($edge | get -o dashed | default false)
            let thick = ($edge | get -o thick | default false)
            let from_end = ($edge | get -o from_end | default "none")
            let to_end = ($edge | get -o to_end | default "arrow")
            $arms = (flow_arms_set $arms $start "l" $dashed $thick)
            $arms = (flow_arms_set $arms $stop "r" $dashed $thick)
            if $start != $stop {
                if $start < $stop {
                    $arms = (flow_arms_set $arms $start "d" $dashed $thick)
                    $arms = (flow_arms_set $arms $stop "u" $dashed $thick)
                } else {
                    $arms = (flow_arms_set $arms $start "u" $dashed $thick)
                    $arms = (flow_arms_set $arms $stop "d" $dashed $thick)
                }
                let lo = ([$start $stop] | math min)
                let hi = ([$start $stop] | math max)
                for row in ($lo + 1)..<($hi) {
                    $arms = (flow_arms_set $arms $row "u" $dashed $thick)
                    $arms = (flow_arms_set $arms $row "d" $dashed $thick)
                }
            }
            # The dash run belongs to the row the head stands on: the line leaves
            # the source, turns in the gutter, and runs beside its arrowhead. A run
            # on the source row would leave the arm cell and end nowhere.
            if $last > ($first + 1) {
                for at in ($first + 1)..<($last) {
                    $grid = (flow_run_put $grid $at $stop "─" $dashed $flip $full $thick)
                }
            }
            $heads = ($heads | append {row: $stop, end: $to_end, dashed: $dashed, thick: $thick})
            # The source end takes the first cell the edge holds past the source's
            # border: the cell a straight crossing opens with. An edge that turns in
            # the gutter has no such cell, so its corner keeps both its arms.
            if $from_end != "none" and $start == $stop {
                $origins = ($origins | append {row: $start, end: $from_end, dashed: $dashed, thick: $thick})
            }
            let row = ($rows | get $at)
            if $row >= 0 {
                $labels = ($labels | append {row: $row, label: ($edge | get label)})
            }
        }
        # A gutter of no cells has no column of its own to write: the arrowhead
        # stands in the source box's border and the target box keeps its wall.
        if ($gutters | get $index) > 0 {
            for row in 0..<($tall) {
                let glyph = (flow_styled ($arms | get $row))
                if $glyph != "" {
                    $grid = (flow_put $grid $first $row $glyph $flip $full)
                }
            }
        }
        # The source end goes down after the arms, so the head stands in the first
        # cell of the crossing rather than under a junction it shares the cell
        # with. A gutter of one cell is the head's alone, so only a wider one has a
        # cell of its own to give.
        if ($gutters | get $index) > 0 and $first < $last {
            for origin in $origins {
                $grid = (
                    flow_end_put $grid $first ($origin | get row) ($origin | get end) "◀" 1 0 $flip $full ($origin | get dashed) ($origin | get thick)
                )
            }
        }
        # The arrowhead goes down last, so a one-cell gutter reads as the arrow it
        # carries rather than as the junction it shares the cell with.
        for head in $heads {
            $grid = (
                flow_end_put $grid $last ($head | get row) ($head | get end) "▶" -1 0 $flip $full ($head | get dashed) ($head | get thick)
            )
        }
        for label in $labels {
            $grid = (flow_text $grid ($label | get label) ($first + 1) ($label | get row) $flip $full)
        }
    }

    # A rail carries an edge that does not reach the next column: down out of the
    # source, across below the boxes, and up into the target. A source with another
    # box under it has no room to descend where it stands: the rail turns out of
    # the column on the free row below the box and descends in the cell reserved
    # beside the band, so the box below keeps every border and its label. The chain
    # up into the target climbs only the cells the boxes leave clear, so a box
    # stacked under the target keeps its borders and its label too, and the chain
    # starts past it instead of through it. Both walks read the picture the boxes
    # and the arrows between them drew, so one rail never reroutes another. Every
    # cell a rail writes is reserved as it draws it, so a rail crossing one written
    # before reads as the junction both lines hold instead of a line laid over a
    # dash.
    let drawn = $grid
    mut rail = 0
    mut taken = []
    mut owned = []
    for index in 0..<($many) {
        $taken = ($taken | append 0)
    }
    for edge in $edges {
        let name = ($edge | get from)
        let to = ($edge | get to)
        let dashed = ($edge | get -o dashed | default false)
        let thick = ($edge | get -o thick | default false)
        let from_end = ($edge | get -o from_end | default "none")
        let to_end = ($edge | get -o to_end | default "arrow")
        if (wall_edge $cluster_of $edge) { continue }
        let start = ($layer | get -o $name)
        let stop = ($layer | get -o $to)
        if $start == null or $stop == null { continue }
        if $stop == ($start + 1) { continue }
        let below = (($mid_of | get $name) + 1)
        let above = (($mid_of | get $to) + 1)
        let from = (flow_center ($lefts | get $start) ($widths | get $start))
        let into = (flow_center ($lefts | get $stop) ($widths | get $stop))
        let across = ($tall + 1 + $rail)
        mut lo = (([$from $into] | math min))
        mut hi = (([$from $into] | math max))
        $rail = $rail + 1
        $owned = (rail_own $owned $from $below true true false true $dashed $thick)
        $grid = (flow_put $grid $from $below (rail_glyph $owned $from $below) $flip $full)
        if ($bands | get $start | last) == $name {
            for row in ($below + 1)..<($across) {
                $owned = (rail_own $owned $from $row false false true true $dashed $thick)
                $grid = (flow_put $grid $from $row (rail_glyph $owned $from $row) $flip $full)
            }
            # The source end takes the first cell of that descent, under the `┬`
            # joint the source's own border carries.
            if $from_end != "none" {
                $grid = (flow_end_put $grid $from ($below + 1) $from_end "▲" 0 1 $flip $full $dashed $thick)
            }
            let leftward = ($into < $from)
            let run = (rail_run $grid $owned ($lo + 1) ($hi) $across $flip $full $dashed $thick)
            $grid = ($run | get grid)
            $owned = ($run | get owned)
            $owned = (rail_own $owned $from $across $leftward (not $leftward) true false $dashed $thick)
            $grid = (flow_put $grid $from $across (rail_glyph $owned $from $across) $flip $full)
            $owned = (rail_own $owned $into $across (not $leftward) $leftward true false $dashed $thick)
            $grid = (flow_put $grid $into $across (rail_glyph $owned $into $across) $flip $full)
        } else {
            let side = (($lefts | get $start) + ($widths | get $start) + ($taken | get $start))
            $taken = ($taken | update $start (($taken | get $start) + 1))
            $lo = (([$into $side] | math min))
            $hi = (([$into $side] | math max))
            $owned = (rail_own $owned $from ($below + 1) false true true false $dashed $thick)
            $grid = (flow_put $grid $from ($below + 1) (rail_glyph $owned $from ($below + 1)) $flip $full)
            let along = (rail_run $grid $owned ($from + 1) ($side) ($below + 1) $flip $full $dashed $thick)
            $grid = ($along | get grid)
            $owned = ($along | get owned)
            $owned = (rail_own $owned $side ($below + 1) true false false true $dashed $thick)
            $grid = (flow_put $grid $side ($below + 1) (rail_glyph $owned $side ($below + 1)) $flip $full)
            for row in ($below + 2)..<($across) {
                $owned = (rail_own $owned $side $row false false true true $dashed $thick)
                $grid = (flow_put $grid $side $row (rail_glyph $owned $side $row) $flip $full)
            }
            $owned = (rail_own $owned $side $across true false true false $dashed $thick)
            $grid = (flow_put $grid $side $across (rail_glyph $owned $side $across) $flip $full)
            let run = (rail_run $grid $owned ($lo + 1) ($hi) $across $flip $full $dashed $thick)
            $grid = ($run | get grid)
            $owned = ($run | get owned)
            $owned = (rail_own $owned $into $across false true true false $dashed $thick)
            $grid = (flow_put $grid $into $across (rail_glyph $owned $into $across) $flip $full)
        }
        # How far up the chain climbs: the cells the boxes leave clear between the
        # rail's own row and the head, and nothing else. The grid holds the card
        # mirrored when the flow reads right to left, so the walk reads the column
        # the chain wrote in rather than the one the layout names.
        let column = (if $flip { $full - 1 - $into } else { $into })
        mut meet = $across
        mut reach = ($across - 1)
        while $reach > $above {
            if ($drawn | get $reach | get $column) != " " { break }
            $meet = $reach
            $reach = $reach - 1
        }
        for row in $meet..<($across) {
            $owned = (rail_own $owned $into $row false false true true $dashed $thick)
            $grid = (flow_put $grid $into $row (rail_glyph $owned $into $row) $flip $full)
        }
        $grid = (flow_end_put $grid $into ($above + 1) $to_end "▲" 0 1 $flip $full $dashed $thick)
        let label = ($edge | get label)
        if $label != "" and ($hi - $lo) > (($label | str length -g) + 4) {
            $grid = (flow_text $grid $label ($lo + 2) $across $flip $full)
        }
    }

    $grid | each { |row| $row | str join "" }
}
