use ../layout.nu *
use ../draw.nu *
use ../core.nu *
use rail.nu *
use wall.nu *
use note.nu *

# The card's lines for a vertical flow. Layers become rows; the gutter is the channel's
# depth between the rows under a layer, and the room two boxes of a layer keep.
export def flow_rows_tb [graph: record, flip: bool, gutter: int = $FLOW_GUTTER] {
    let nodes = ($graph | get nodes)
    let edges = ($graph | get edges)
    let names = ($nodes | get name)
    let layer = (flow_layers $names $edges)
    let bands = (flow_columns $names $layer)
    let many = ($bands | length)
    mut label_of = {}
    mut shape_of = {}
    mut bar_of = {}
    mut rows_of = {}
    for node in $nodes {
        $label_of = ($label_of | upsert ($node | get name) ($node | get label))
        $shape_of = ($shape_of | upsert ($node | get name) ($node | get -o shape | default ""))
        $bar_of = ($bar_of | upsert ($node | get name) ($node | get -o bar | default ""))
        $rows_of = ($rows_of | upsert ($node | get name) ($node | get -o rows | default []))
    }
    let clusters = ($graph | get -o clusters | default [])
    mut cluster_of = {}
    for cluster in $clusters {
        $cluster_of = ($cluster_of | upsert ($cluster | get id) $cluster)
    }
    # The notes the block attaches to its states, and the ones that name no drawn id.
    let split = (flow_notes_split ($graph | get -o notes | default []) $names)
    let notes_of = ($split | get of)
    let free = ($split | get free)
    mut widths = {}
    mut heights = {}
    for node in $nodes {
        let name = ($node | get name)
        let cluster = ($cluster_of | get -o $name)
        mut wide = 0
        mut tall = 0
        if $cluster != null {
            let card = ($cluster | get -o card | default [])
            let inner = (
                if ($card | is-empty) { 0 } else { $card | each { |line| $line | str length -g } | math max }
            )
            let title = ($cluster | get -o title | default $name)
            $wide = ([($inner + 4) (($title | str length -g) + 6)] | math max)
            $tall = (($card | length) + 2)
        } else if ($bar_of | get $name) != "" {
            # A bar is its own one-row run: no walls stand around it, and the label
            # it was declared with is never drawn.
            $wide = $FLOW_BAR_SPAN
            $tall = 1
        } else {
            # A box's size is the longest of its title and member rows, plus the walls
            # and the cells its shape spends; a rows box is a row per member taller.
            let size = (flow_node_size ($label_of | get $name) ($shape_of | get $name) ($rows_of | get $name))
            $wide = ($size | get wide)
            $tall = ($size | get tall)
        }
        $widths = ($widths | upsert $name $wide)
        $heights = (
            $heights | upsert $name ($tall + (($notes_of | get -o $name | default []) | length))
        )
    }

    # Boxes of one layer stand shoulder to shoulder, in the order the block named
    # them. A state carrying notes reserves the width of the widest note row beside
    # its box, so the annotation stands inside its own band.
    mut left_of = {}
    mut band_width = []
    for band in $bands {
        mut at = 0
        for name in $band {
            $left_of = ($left_of | upsert $name $at)
            let cells = (flow_note_cells ($widths | get $name) ($notes_of | get -o $name | default []))
            $at = $at + $cells + $gutter
        }
        $band_width = ($band_width | append ($at - $gutter))
    }
    let across = ($band_width | math max)
    let channel = (flow_channel_depth $gutter)

    # An edge that does not reach the next layer runs down a channel of its own
    # beside the boxes, so no box ever has a line through it. An edge that names a
    # container is a wall connection, never a rail, so it reserves no channel: the
    # counter matches the guards that leave it out of the rail pass below.
    mut rails = 0
    for edge in $edges {
        if ($cluster_of | get -o ($edge | get from)) != null { continue }
        if ($cluster_of | get -o ($edge | get to)) != null { continue }
        let from = ($layer | get -o ($edge | get from))
        let to = ($layer | get -o ($edge | get to))
        if $from == null or $to == null { continue }
        if $to != ($from + 1) { $rails = $rails + 1 }
    }
    # The state family draws its connector by the chain convention: the box's
    # bottom border stays whole, and the vertical drops from the box's own center
    # with the head in the row under it. A connector that shares its source or its
    # target with another keeps the standing run, so a fan still joins on the row
    # between the bands.
    let chain = ($graph | get -o state | default false)
    mut out_of = {}
    mut into_of = {}
    for edge in $edges {
        let up = ($layer | get -o ($edge | get from))
        let down = ($layer | get -o ($edge | get to))
        if $up == null or $down == null { continue }
        if $down != ($up + 1) { continue }
        let name = ($edge | get from)
        let end = ($edge | get to)
        $out_of = ($out_of | upsert $name (($out_of | get -o $name | default 0) + 1))
        $into_of = ($into_of | upsert $end (($into_of | get -o $end | default 0) + 1))
    }

    # A transition label stands beside its arrowhead, so the card is as wide as the
    # widest label placed there needs. Every other row keeps the width its boxes
    # give it: a row the label does not reach loses its tail to the trim.
    mut labelled = 0
    for edge in $edges {
        let label = ($edge | get label)
        if $label == "" { continue }
        let name = ($edge | get from)
        let end = ($edge | get to)
        let up = ($layer | get -o $name)
        let down = ($layer | get -o $end)
        if $up == null or $down == null { continue }
        if $down != ($up + 1) { continue }
        let source = (flow_center ($left_of | get $name) ($widths | get $name))
        let target = (flow_center ($left_of | get $end) ($widths | get $end))
        let alone = (
            (($out_of | get -o $name | default 0) == 1) and ($into_of | get -o $end | default 0) == 1
        )
        let tip = (
            if $chain and $alone and ($bar_of | get $name) == "" {
                flow_chain_drop $source ($left_of | get $end) ($widths | get $end)
            } else {
                $target
            }
        )
        let need = ($tip + 2 + ($label | str length -g))
        if $need > $labelled { $labelled = $need }
    }
    let edge_width = (if $rails > 0 { $across + ($rails * 2) } else { $across })
    # A free note stands below every band, so its row sets the card's width alone.
    let full = ([$edge_width $labelled (flow_note_need $free)] | math max)

    # Bands take the height of their tallest member: a container band holds the card
    # its members drew, walls and title included, a plain box is three rows, and a
    # bar one, and the bands below start past the tallest. A plain box in a band with
    # a container or a bar keeps its three rows, and its exit drops to the band's
    # elbow row.
    mut band_heights = []
    for band in $bands {
        mut tall = 1
        for name in $band {
            let one = ($heights | get $name)
            if $one > $tall { $tall = $one }
        }
        $band_heights = ($band_heights | append $tall)
    }
    mut starts = []
    mut at = 0
    for index in 0..<($many) {
        $starts = ($starts | append $at)
        $at = $at + ($band_heights | get $index) + $channel
    }
    # The card ends where the last band's tallest box does. A band of plain boxes
    # is three rows; a lone empty container is two, so the card carries no blank
    # row under its bottom wall.
    let last_top = ($starts | last)
    mut last_height = 0
    for name in ($bands | last) {
        let one = ($heights | get $name)
        if $one > $last_height { $last_height = $one }
    }
    let body = ($last_top + $last_height)
    # The free notes take their own rows at the card's foot, under every rail.
    let height = ($body + $rails + ($free | length))
    mut grid = (grid_new $height $full)
    mut mid_of = {}
    mut bottom_of = {}
    for index in 0..<($many) {
        let band = ($bands | get $index)
        let top = ($starts | get $index)
        for name in $band {
            let span = ($widths | get $name)
            let cluster = ($cluster_of | get -o $name)
            if $cluster != null {
                $grid = (
                    flow_container_box $grid ($left_of | get $name) $top $span (
                        $cluster | get -o title | default $name
                    ) ($cluster | get -o card | default []) $full
                )
            } else if ($bar_of | get $name) != "" {
                $grid = (flow_bar $grid ($left_of | get $name) $top $span false $full)
            } else {
                $grid = (flow_node_box $grid ($left_of | get $name) $top $span ($label_of | get $name) ($shape_of | get $name) ($rows_of | get $name) false $full)
            }
            # A note stands under its state's box, inside the band its box stands in:
            # a transition leaves the box below the last of them.
            let mine = ($notes_of | get -o $name | default [])
            let base = ($top + ($heights | get $name) - ($mine | length))
            $grid = (flow_note_plate $grid $mine ($left_of | get $name) $base $span $full)
            # A bar is one row, so the row a line meets it on is the row it draws.
            $mid_of = (
                $mid_of | upsert $name (if ($bar_of | get $name) != "" { $top } else { $top + 1 })
            )
            $bottom_of = ($bottom_of | upsert $name (($top + ($heights | get $name)) - 1))
        }
    }

    for index in 0..<($many - 1) {
        let elbow = ($starts | get $index) + ($band_heights | get $index)
        let head_row = ($elbow + $channel) - 1
        mut arms = (flow_arms_new $full)
        mut arrows = []
        for edge in $edges {
            let name = ($edge | get from)
            let to = ($edge | get to)
            if ($layer | get -o $name) != $index { continue }
            if ($layer | get -o $to) != ($index + 1) { continue }
            let from = (flow_center ($left_of | get $name) ($widths | get $name))
            let into = (flow_center ($left_of | get $to) ($widths | get $to))
            let alone = (
                (($out_of | get -o $name | default 0) == 1) and ($into_of | get -o $to | default 0) == 1
            )
            let straight = ($chain and $alone)
            let bar_from = ($bar_of | get $name)
            let bar_to = ($bar_of | get $to)
            # A bar's line is its own run, so a transition leaves it from one of its
            # cells: the drop a straight chain slides over the target comes back to
            # the bar, whichever cell of it the target's wall stands under.
            mut drop = (
                if $straight {
                    flow_chain_drop $from ($left_of | get $to) ($widths | get $to)
                } else {
                    $from
                }
            )
            if $bar_from != "" {
                let own = ($left_of | get $name)
                $drop = ([([$drop $own] | math max) ($own + ($widths | get $name) - 1)] | math min)
            }
            let dashed = ($edge | get -o dashed | default false)
            let thick = ($edge | get -o thick | default false)
            let from_end = ($edge | get -o from_end | default "none")
            let to_end = ($edge | get -o to_end | default "arrow")
            let below = ($bottom_of | get $name)
            # A note's row stands in the cells below a box: a drop on its text comes back beside it.
            if $straight and $bar_from == "" {
                $drop = (flow_drop_pick $grid $drop ($left_of | get $to) ($widths | get $to) ($below + 1) $elbow)
            }
            # The clamped drop is the bar's own cell, never the target's: a bar source
            # keeps the head over the box it points at and reaches it along the elbow.
            let tip = (if $straight and $bar_from == "" { $drop } else { $into })
            if not $chain { $grid = (flow_carve_put $grid $from $below $thick) }
            for row in ($below + 1)..<($elbow) {
                $grid = (flow_run_put $grid $drop $row "│" $dashed false $full $thick)
            }
            # A bar has no border to keep whole and none to carve: its own row is the
            # line the transition meets, so the meet cell draws the mixed junction
            # `╪` — the bar's double horizontal carrying the connector's single
            # vertical — where the run leaves or lands.
            if $bar_from != "" { $grid = (grid_put $grid $drop ($mid_of | get $name) "╪") }
            if $bar_to != "" { $grid = (grid_put $grid $tip ($mid_of | get $to) "╪") }
            $arms = (flow_arms_set $arms $drop "u" $dashed $thick)
            $arms = (flow_arms_set $arms $tip "d" $dashed $thick)
            if $drop != $tip {
                if $tip > $drop {
                    $arms = (flow_arms_set $arms $drop "r" $dashed $thick)
                    $arms = (flow_arms_set $arms $tip "l" $dashed $thick)
                } else {
                    $arms = (flow_arms_set $arms $drop "l" $dashed $thick)
                    $arms = (flow_arms_set $arms $tip "r" $dashed $thick)
                }
                let lo = ([$drop $tip] | math min)
                let hi = ([$drop $tip] | math max)
                for at in ($lo + 1)..<($hi) {
                    $arms = (flow_arms_set $arms $at "l" $dashed $thick)
                    $arms = (flow_arms_set $arms $at "r" $dashed $thick)
                }
            }
            # The source end stands in the first cell under the source's border, where
            # the edge runs straight through it: a cell it turns in keeps its junction.
            let origin = (if $from_end == "none" { null } else { {at: $drop, row: ($below + 1), end: $from_end} })
            $arrows = ($arrows | append {at: $tip, label: ($edge | get label), end: $to_end, origin: $origin, dashed: $dashed, thick: $thick})
        }
        for at in 0..<($full) {
            let glyph = (flow_styled ($arms | get $at))
            if $glyph != "" { $grid = (grid_put $grid $at $elbow $glyph) }
        }
        $grid = (flow_channel_run $grid $arrows $elbow $head_row $full)
        for arrow in $arrows {
            $grid = (flow_end_put $grid ($arrow | get at) $head_row ($arrow | get end) "▼" 0 -1 false $full ($arrow | get dashed) ($arrow | get thick))
            let origin = ($arrow | get origin)
            if $origin == null { continue }
            let cell = ($arms | get ($origin | get at))
            if ($cell | get l) or ($cell | get r) { continue }
            $grid = (flow_end_put $grid ($origin | get at) ($origin | get row) ($origin | get end) "▲" 0 1 false $full ($arrow | get dashed) ($arrow | get thick))
        }
        # A label takes the cells right of its arrowhead, up to whatever stands next
        # on that row: another arrowhead, a label placed before it, or the card's
        # edge. A run too short for the text cuts it with `…`; a run of one cell
        # carries no label at all, and a label whose cut cannot honour its run is
        # dropped with it — so no label erases a head or a sibling.
        mut held = []
        for arrow in $arrows {
            let label = ($arrow | get label)
            if $label == "" { continue }
            let at = (($arrow | get at) + 2)
            mut room = ($full - $at)
            for head in ($arrows | get at) {
                if $head > $at and ($head - 1 - $at) < $room { $room = ($head - 1 - $at) }
            }
            for cell in $held {
                let from = ($cell | get from)
                if $from <= $at and ($cell | get to) > $at { $room = 0 }
                if $from > $at and ($from - 1 - $at) < $room { $room = ($from - 1 - $at) }
            }
            if $room <= 0 { continue }
            let shown = (label_cut $label $room)
            if ($shown | str length -g) > $room { continue }
            $grid = (flow_text $grid $shown $at $head_row false $full)
            $held = ($held | append {from: $at, to: ($at + ($shown | str length -g))})
        }
    }

    # The channels: out of the source along its own row as far as the boxes leave
    # it clear, down into a row of its own when a box stands on that way, beside
    # the boxes, and left into the target. A tail writes only where no box drew,
    # and a rail with no such way out of its source is left out of the card rather
    # than cut through a box to reach its channel. The walks read the picture the
    # boxes and the arrows between them drew, so one rail never reroutes another.
    # Every cell a rail writes is reserved as it draws it, so a rail crossing one
    # written before reads as the junction both lines hold instead of a dash laid
    # over a vertical.
    let drawn = $grid
    mut rail = 0
    mut floor = $body
    mut owned = []
    mut turn_taken = []
    mut labels = []
    for edge in $edges {
        let name = ($edge | get from)
        let to = ($edge | get to)
        let dashed = ($edge | get -o dashed | default false)
        let thick = ($edge | get -o thick | default false)
        let from_end = ($edge | get -o from_end | default "none")
        let to_end = ($edge | get -o to_end | default "arrow")
        # A container is a wall box to the rails: a rank-skip edge that touches
        # one is left out of the card rather than routed through its chrome.
        if ($cluster_of | get -o $name) != null { continue }
        if ($cluster_of | get -o $to) != null { continue }
        let start = ($layer | get -o $name)
        let stop = ($layer | get -o $to)
        if $start == null or $stop == null { continue }
        if $stop == ($start + 1) { continue }
        let here = ($mid_of | get $name)
        let there = ($mid_of | get $to)
        let out = (($left_of | get $name) + ($widths | get $name) - 1)
        let back = (($left_of | get $to) + ($widths | get $to) - 1)
        let channel = ($across + 1 + ($rail * 2))

        # How far along its own row the tail runs: the cells the boxes leave clear,
        # and nothing else. That row is the whole of what its dashes occupy.
        mut row_end = $out
        for at in ($out + 1)..<($channel) {
            if ($drawn | get $here | get $at) != " " { break }
            $row_end = $at
        }
        # A box standing in that row leaves the tail the cells before it, and the
        # one it turns down in has to be clear all the way to the rail's own row,
        # unclaimed by another rail and free of any label already placed: two
        # descents in one column would merge into a single channel, and a descent
        # through a label would cut the text a rail already reserved.
        mut turn = -1
        if $row_end < ($channel - 1) {
            for at in ($out + 1)..<($row_end + 1) {
                mut clear = true
                for down in ($here + 1)..<($floor) {
                    if ($drawn | get $down | get $at) != " " { $clear = false; break }
                }
                if (rail_label_crosses $labels $at ($here + 1) $floor) { $clear = false }
                if $clear and ($at not-in $turn_taken) { $turn = $at }
            }
            # Neither the row nor a cell of it reaches the channel: the edge is
            # drawn nowhere rather than over the boxes that block it.
            if $turn < 0 { continue }
            $turn_taken = ($turn_taken | append $turn)
        }
        $rail = $rail + 1
        # A labelled transition takes the cells of the rail's own run that stand
        # nearest its channel: from the first cell past the corner the run turns in,
        # up to the cell before the glyph that ends the run at its channel. At full
        # span the text reaches both ends, so no cell of dash is promised either
        # side. The row and the channel are the rail's own, so the text is reserved
        # before the run is painted: the run leaves those cells alone, a later run
        # and every descent skip them, and no cell ever holds both a dash and a
        # letter.
        let turned = ($row_end < ($channel - 1))
        let text_row = (if $turned { $floor } else { $here })
        let text_from = (if $turned { $turn } else { $out })
        # A rail into its own source lands its head on the row the text would take,
        # in the cell past that source's border. The head keeps its cell: the text
        # starts past it, so the arrowhead survives and no letter fuses to the box.
        mut free = ($text_from + 1)
        if $text_row == $there and ($back + 2) > $free { $free = ($back + 2) }
        let room = ($channel - 1 - $free)
        mut text = ""
        mut text_at = 0
        if $room > 0 and ($edge | get label) != "" {
            let shown = (label_cut ($edge | get label) $room)
            let at = ($channel - 1 - ($shown | str length -g))
            let span = ($shown | str length -g)
            # The cut keeps a character of the text, so a run of one cell comes back
            # one cell too long. Such a run carries no label: it is dropped rather
            # than drawn over the head that owns the cell before it.
            if $span <= $room and $at >= $free and not (rail_label_holds $labels $at $text_row $span) {
                $text = $shown
                $text_at = $at
                $labels = ($labels | append {at: $at, to: ($at + $span), row: $text_row})
            }
        }
        if $turned {
            # A box stands in the row: the tail turns down before it, reaches the
            # channel along the rail's own row, and climbs beside the boxes.
            let leave = (rail_run $grid $owned $labels ($out + 1) ($turn) $here $dashed $thick)
            $grid = ($leave | get grid)
            $owned = ($leave | get owned)
            $owned = (rail_own $owned $turn $here true false false true $dashed $thick)
            $grid = (grid_put $grid $turn $here (rail_glyph $owned $turn $here))
            for down in ($here + 1)..<($floor) {
                $owned = (rail_own $owned $turn $down false false true true $dashed $thick)
                $grid = (grid_put $grid $turn $down (rail_glyph $owned $turn $down))
            }
            $owned = (rail_own $owned $turn $floor false true true false $dashed $thick)
            $grid = (grid_put $grid $turn $floor (rail_glyph $owned $turn $floor))
            let along = (rail_run $grid $owned $labels ($turn + 1) ($channel) $floor $dashed $thick)
            $grid = ($along | get grid)
            $owned = ($along | get owned)
            $owned = (rail_own $owned $channel $floor true false true false $dashed $thick)
            $grid = (grid_put $grid $channel $floor (rail_glyph $owned $channel $floor))
            for down in ($there + 1)..<($floor) {
                $owned = (rail_own $owned $channel $down false false true true $dashed $thick)
                $grid = (grid_put $grid $channel $down (rail_glyph $owned $channel $down))
            }
            $owned = (rail_own $owned $channel $there true false false true $dashed $thick)
            $grid = (grid_put $grid $channel $there (rail_glyph $owned $channel $there))
            $floor = $floor + 1
        } else {
            # The row is clear to the channel: the tail joins it where it stands.
            let upward = ($there < $here)
            let leave = (rail_run $grid $owned $labels ($out + 1) ($channel) $here $dashed $thick)
            $grid = ($leave | get grid)
            $owned = ($leave | get owned)
            $owned = (rail_own $owned $channel $here true false $upward (not $upward) $dashed $thick)
            $grid = (grid_put $grid $channel $here (rail_glyph $owned $channel $here))
            let lo = ([$here $there] | math min)
            let hi = ([$here $there] | math max)
            for down in ($lo + 1)..<($hi) {
                $owned = (rail_own $owned $channel $down false false true true $dashed $thick)
                $grid = (grid_put $grid $channel $down (rail_glyph $owned $channel $down))
            }
            $owned = (rail_own $owned $channel $there true false (not $upward) $upward $dashed $thick)
            $grid = (grid_put $grid $channel $there (rail_glyph $owned $channel $there))
        }
        # The target side joins the channel and comes back over the cells the boxes
        # leave clear, so a sibling standing right of the target keeps its borders
        # and its label, and the run starts past it instead of through it. A cell a
        # channel already joins on that row keeps its arms and gains the run's, so
        # two rails into one target each keep the join that feeds the head.
        mut meet = $channel
        mut reach = ($channel - 1)
        while $reach > $back {
            if ($drawn | get $there | get $reach) != " " { break }
            $meet = $reach
            $reach = $reach - 1
        }
        let meet_run = (rail_run $grid $owned $labels $meet ($channel) $there $dashed $thick)
        $grid = ($meet_run | get grid)
        $owned = ($meet_run | get owned)
        $grid = (flow_end_put $grid ($back + 1) $there $to_end "◀" 1 0 false $full $dashed $thick)
        # The source end stands in the first cell past the source's border; a run that turns there keeps its corner.
        if $from_end != "none" and $turn != ($out + 1) {
            $grid = (flow_end_put $grid ($out + 1) $here $from_end "◀" 1 0 false $full $dashed $thick)
        }
        if $text != "" {
            $grid = (flow_text $grid $text $text_at $text_row false $full)
        }
    }

    let grid = (flow_note_tail $grid $free $floor $full)
    let lines = ($grid | first ($floor + ($free | length)) | each { |row| $row | str join "" | str trim --right })
    if not $flip { return $lines }
    $lines | reverse | each { |line| $line | split chars | each { |ch| flow_vflip $ch } | str join "" }
}
