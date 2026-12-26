use ../core.nu *
use ../draw.nu *
use lanes.nu *

# ─── Frames ──────────────────────────────────────────────────────────────────

# The cells a frame claims: the outer borders of the lanes its members use. A frame
# with no member spans every lane, so its wall still draws around the card.
export def seq_frame_edges [lanes: list, lane_of: record, labels: list, centers: list, padding: int] {
    let used = (
        if ($lanes | is-empty) {
            [0 (($labels | length) - 1)]
        } else {
            $lanes | each { |id| $lane_of | get -o $id | default 0 }
        }
    )
    let lo = ($used | math min)
    let hi = ($used | math max)
    {
        left: (($centers | get $lo) - ((seq_reach ($labels | get $lo) $padding) | get left))
        right: (($centers | get $hi) + ((seq_reach ($labels | get $hi) $padding) | get right))
    }
}

# The deepest frame a body opens: the columns a card reserves past its lanes, one
# per depth, so every frame's walls are their own cells outside the lane boxes.
export def seq_frame_depth [body: list] {
    mut open = 0
    mut deepest = 0
    for item in $body {
        let kind = ($item | get kind)
        if $kind == "frame_top" {
            $open = $open + 1
            if $open > $deepest { $deepest = $open }
        } else if $kind == "frame_bottom" {
            $open = $open - 1
        }
    }
    $deepest
}

# A frame label cut to the cells its wall row has between the corner cells, keeping
# one blank cell either side of the text.
export def seq_frame_text [label: string, left: int, right: int, width: int] {
    let budget = ([($right - $left - 4) ($width - $left - 4)] | math min)
    if $label == "" or $budget < 2 { return "" }
    label_cut $label $budget
}

# The cells a plan paints past the lanes it stands among: the note box, or the loop
# a message into its own lane hooks beside that lane. `null` answers every other row
# — an arrow, which stays between its two lanes, and a frame wall, whose columns
# follow from the content the frame holds, so counting its own wall as content would
# clear its parent twice.
def seq_plan_extent [plan: record] {
    let kind = ($plan | get kind)
    if $kind == "loop" {
        let hook = ($plan | get hook)
        let end = (($plan | get start) + (($plan | get text) | str length -g))
        return {left: $hook, right: ([($hook + 2) ($end - 1)] | math max)}
    }
    if $kind != "note" { return null }
    {left: ($plan | get left), right: ($plan | get right)}
}

# The columns a frame must clear: every cell its members paint past the lane boxes
# widens the wall of each frame they stand inside, so a note beside a lane and the
# hook of a message into its own lane stay inside their frame.
export def seq_frame_extents [plans: list] {
    mut need = {}
    for plan in ($plans | reverse) {
        let extent = (seq_plan_extent $plan)
        if $extent == null { continue }
        for wall in ($plan | get -o walls | default []) {
            let key = (($wall | get frame) | into string)
            let left = ($extent | get left)
            let right = ($extent | get right)
            let held = ($need | get -o $key)
            if $held == null {
                $need = ($need | upsert $key {left: $left, right: $right})
                continue
            }
            $need = (
                $need
                | upsert $key {
                    left: ([($held | get left) $left] | math min)
                    right: ([($held | get right) $right] | math max)
                }
            )
        }
    }
    $need
}

# The cells a plan's row needs drawn: the rightmost wall it stands inside, the
# frame corner it draws, the hook a message into its own lane draws, and the cell
# after its text.
export def seq_plan_reach [plan: record] {
    mut need = 0
    for wall in ($plan | get -o walls | default []) {
        let at = ($wall | get right) + 1
        if $at > $need { $need = $at }
    }
    let kind = ($plan | get kind)
    if $kind in ["frame_top" "frame_div" "frame_bottom" "note"] {
        let at = ($plan | get right) + 1
        if $at > $need { $need = $at }
    }
    if $kind == "loop" {
        let at = ($plan | get start) - 1
        if $at > $need { $need = $at }
    }
    let text = ($plan | get -o text | default "")
    if $text != "" {
        let at = ($plan | get start) + ($text | str length -g) + 1
        if $at > $need { $need = $at }
    }
    $need
}

# One cell, written only when the card has that column. A loop beside the last
# lane has nowhere to go on a card exactly as wide as the boxes, and a clipped
# hook reads better than a crash.
export def seq_put [grid: list, at: int, row: int, ch: string, full: int] {
    if $at >= $full { return $grid }
    grid_put $grid $at $row $ch
}

# The side wall of every frame open at a plan's row, one `│` per frame either side.
export def seq_walls_put [grid: list, plan: record, row: int, full: int] {
    mut out = $grid
    for wall in ($plan | get -o walls | default []) {
        $out = (seq_put $out ($wall | get left) $row "│" $full)
        $out = (seq_put $out ($wall | get right) $row "│" $full)
    }
    $out
}

# One frame wall row: the enclosing frames' side walls, this frame's corner cells,
# the run between them, and its label when it has one.
export def seq_frame_row [grid: list, plan: record, row: int, open: string, close: string, full: int] {
    let left = ($plan | get left)
    let right = ($plan | get right)
    mut out = (seq_walls_put $grid $plan $row $full)
    $out = (seq_put $out $left $row $open $full)
    $out = (seq_put $out $right $row $close $full)
    for at in ($left + 1)..<$right {
        $out = (seq_put $out $at $row "─" $full)
    }
    let text = ($plan | get -o text | default "")
    if $text != "" {
        let start = ($plan | get start)
        $out = (seq_put $out ($start - 1) $row " " $full)
        $out = (flow_text $out $text $start $row false $full)
        $out = (seq_put $out ($start + ($text | str length -g)) $row " " $full)
    }
    $out
}
