use ../core.nu *
use ../draw.nu *
use frames.nu *
use lanes.nu *
use life.nu *
use parse.nu *

# ─── Draw ────────────────────────────────────────────────────────────────────

# One note prepared for drawing: the cells its box claims and the text it centres
# between its walls. A note over a lane, or over a pair, spans those lanes' boxes.
# A note beside a lane takes the cells on that side of its box, one cell clear of
# it, and slides back inside the columns the frames reserve when it would cross
# them, so its text cuts with `…` rather than taking a wall's cell.
def seq_note_plan [note: record, lane_of: record, labels: list, centers: list, padding: int, width: int, reserve: int] {
    let lanes = (($note | get lanes) | each { |id| $lane_of | get $id })
    let kind = ($note | get kind)
    let extent = (
        if $kind == "over" {
            let lo = ($lanes | math min)
            let hi = ($lanes | math max)
            let first = ($centers | get $lo)
            let last = ($centers | get $hi)
            {
                left: ($first - ((seq_reach ($labels | get $lo) $padding) | get left))
                right: ($last + ((seq_reach ($labels | get $hi) $padding) | get right))
            }
        } else {
            let lane = ($lanes | first)
            let center = ($centers | get $lane)
            let reach = (seq_reach ($labels | get $lane) $padding)
            let box = ([((($note | get text) | str length -g) + 4) ([($width - 2 * $reserve) 1] | math max)] | math min)
            let left = (
                if $kind == "left" {
                    [($center - ($reach | get left) - $box) $reserve] | math max
                } else {
                    [($center + ($reach | get right) + 1) ($width - $reserve - $box)] | math min
                }
            )
            {left: $left, right: ($left + $box - 1)}
        }
    )
    let left = ([($extent | get left) 0] | math max)
    let right = ([($extent | get right) ($width - 1)] | math min)
    let interior = ($right - $left - 1)
    # The text keeps one blank cell from either wall. A box too narrow to pay for
    # them takes the text bare, because a cut label is never shorter than `…`.
    let written = ($note | get text)
    let room = ($interior - 2)
    let text = (
        if $written == "" or $interior < 2 {
            ""
        } else if ((($written | str length -g) + 2) <= $interior) {
            " " + $written + " "
        } else if $room >= 2 {
            " " + (label_cut $written $room) + " "
        } else {
            label_cut $written $interior
        }
    )
    {
        kind: "note"
        left: $left
        right: $right
        start: ($left + 1 + (((($interior - ($text | str length -g)) / 2)) | math floor | into int))
        text: $text
    }
}

# One message prepared for drawing: the arrow between two lanes with its text cut
# to the cells between them, or the loop a message into its own lane draws. `edge`
# is the cell the bar beside a lane's lifeline takes, so a message that leaves from
# that side of the bar starts past it, and `avoid` is the box a `create` stands on
# this row: the text keeps one blank cell clear of it rather than running under it.
def seq_message_plan [message: record, lane_of: record, centers: list, width: int, edge: int, avoid] {
    let from = ($lane_of | get ($message | get from))
    let to = ($lane_of | get ($message | get to))
    let arrow = {dashed: ($message | get dashed), filled: ($message | get filled)}
    if $from == $to {
        let center = ($centers | get $from)
        # A box a `create` stands on this row claims its own cells, so the hook starts
        # past it rather than through it.
        let hook = (if $avoid == null { $center + 1 } else { ($avoid | get right) + 2 })
        let start = ($hook + 4)
        return (
            $arrow
            | merge {
                kind: "loop"
                lane: $from
                hook: $hook
                start: $start
                text: (seq_text_cut ($message | get text) ($width - $start))
            }
        )
    }
    let lo = ([($centers | get $from) ($centers | get $to)] | math min)
    let hi = ([($centers | get $from) ($centers | get $to)] | math max)
    mut left = ($lo + 1 + $edge)
    mut right = ($hi - 1)
    if $avoid != null {
        if ($avoid | get left) > $lo { $right = ([$right (($avoid | get left) - 2)] | math min) }
        if ($avoid | get right) < $hi { $left = ([$left (($avoid | get right) + 2)] | math max) }
    }
    let budget = ([($right - $left + 1) 0] | math max)
    let text = (seq_text_cut ($message | get text) $budget)
    $arrow
    | merge {
        kind: "arrow"
        from: $from
        to: $to
        edge: $edge
        start: ($left + (((($budget - ($text | str length -g)) / 2)) | math floor | into int))
        text: $text
    }
}

# The plans the card draws, in source order: one per message, one per note, one per
# `create` row, one per `destroy` row, and one per frame wall row (`frame_top`,
# `frame_div`, `frame_bottom`).
# Every plan carries its row and the wall columns of each frame open at it, so a
# member row draws the side walls of all the frames it stands inside. A frame's own
# wall stands one column past the lanes it spans, and each level of nesting stands
# one column further in; a frame holding a member that paints past those lanes
# widens to clear it (see `seq_frame_extents`, whose answer `extents` carries), and
# clears it by one column per level of depth, so a nested frame's wall still stands
# one column inside its parent's. A message plan also carries the box a `create`
# moved onto its row, and keeps its text clear of the activation bar beside the lane
# it leaves from.
def seq_plans [body: list, created: list, lane_of: record, lanes: record, centers: list, width: int, extents: record] {
    let labels = ($lanes | get labels)
    let padding = ($lanes | get padding)
    let depth = (seq_frame_depth $body)
    let rows = (seq_body_rows $body)
    let spans = (seq_activation_spans $body $lane_of)
    mut plans = []
    mut walls = []
    mut boxed = []
    for entry in ($body | enumerate) {
        let item = ($entry | get item)
        let kind = ($item | get kind)
        let row = ($rows | get ($entry | get index))
        if $kind == "frame_top" {
            let edges = (seq_frame_edges ($item | get lanes) $lane_of $labels $centers $padding)
            let offset = ($depth - 1 - ($walls | length))
            let outer = (($edges | get left) - 1 - $offset)
            let base_left = ([$outer 0] | math max)
            let base_right = (($edges | get right) + 1 + $offset)
            let held = ($extents | get -o (($entry | get index) | into string))
            let cleared_left = (if $held == null { $base_left } else { ($held | get left) - 1 - $offset })
            let cleared_right = (if $held == null { $base_right } else { ($held | get right) + 1 + $offset })
            let left = ([([$base_left $cleared_left] | math min) 0] | math max)
            let right = ([$base_right $cleared_right] | math max)
            $plans = (
                $plans
                | append {
                    kind: "frame_top"
                    frame: ($entry | get index)
                    row: $row
                    boxes: []
                    walls: $walls
                    left: $left
                    right: $right
                    start: ($left + 3)
                    text: (seq_frame_text ($item | get label) $left $right $width)
                }
            )
            $walls = ($walls | append {frame: ($entry | get index), left: $left, right: $right})
            continue
        }
        if $kind in ["frame_div" "frame_bottom"] {
            let own = ($walls | last)
            let left = ($own | get left)
            let right = ($own | get right)
            let label = (if $kind == "frame_div" { $item | get label } else { "" })
            $plans = (
                $plans
                | append {
                    kind: $kind
                    row: $row
                    boxes: []
                    walls: ($walls | take (($walls | length) - 1))
                    left: $left
                    right: $right
                    start: ($left + 3)
                    text: (seq_frame_text $label $left $right $width)
                }
            )
            if $kind == "frame_bottom" {
                $walls = ($walls | take (($walls | length) - 1))
            }
            continue
        }
        if $kind == "destroy" {
            $plans = (
                $plans
                | append {
                    kind: "destroy"
                    row: $row
                    boxes: []
                    lane: ($lane_of | get ($item | get id))
                    walls: $walls
                }
            )
            continue
        }
        if $kind == "note" {
            let plan = (seq_note_plan ($item | get note) $lane_of $labels $centers $padding $width $depth)
            $plans = ($plans | append ($plan | merge {row: $row, boxes: [], walls: $walls}))
            continue
        }
        # A standalone activation statement paints no cell of its own: the bar it opens
        # or closes is drawn from the spans, so its plan carries the row only, to keep
        # the walls of the frames it stands inside.
        if $kind in ["activate" "deactivate"] {
            $plans = ($plans | append {kind: $kind, row: $row, boxes: [], walls: $walls})
            continue
        }
        # A `create` row carries the box of a lane no message anchors: the box stands
        # on the statement's own row, and `seq_lane_bounds` starts the lifeline under
        # it. A created lane a message names keeps the box on that message's row, so
        # its own row carries no box — only the walls of the frames it stands inside.
        if $kind == "create" {
            let boxes = (
                if ($item | get anchored) {
                    []
                } else {
                    let lane = ($lane_of | get ($item | get id))
                    let extent = (seq_box_extent $labels $centers $padding $lane)
                    [($extent | merge {lane: $lane})]
                }
            )
            $plans = ($plans | append {kind: "create", row: $row, boxes: $boxes, walls: $walls})
            continue
        }
        let message = ($item | get message)
        let from_lane = ($lane_of | get ($message | get from))
        let to_lane = ($lane_of | get ($message | get to))
        let low = ([$from_lane $to_lane] | math min)
        let edge = (if (seq_lane_barred $spans $low $row) { 1 } else { 0 })
        # A created participant's box stands on the row of the message that first
        # names it, so the message text keeps clear of the cells it claims.
        let boxes = (
            [$from_lane $to_lane]
            | uniq
            | where { |lane| ($lane in $created) and not ($lane in $boxed) }
            | each { |lane|
                (seq_box_extent $labels $centers $padding $lane) | merge {lane: $lane}
            }
        )
        $boxed = ($boxed | append ($boxes | each { |box| $box | get lane }))
        let avoid = (
            if ($boxes | is-empty) {
                null
            } else {
                {
                    left: ($boxes | get left | math min)
                    right: ($boxes | get right | math max)
                }
            }
        )
        let plan = (seq_message_plan $message $lane_of $centers $width $edge $avoid)
        $plans = ($plans | append ($plan | merge {row: $row, boxes: $boxes, walls: $walls}))
    }
    $plans
}

# One arrow between two lanes: a shaft of `─`, spaced when the block wrote the
# dashed form so the last cell before the head is always a dash, ending in the
# arrowhead beside the target's lifeline. The head points the way the message
# travels. A message that leaves from the side where a bar stands starts one cell
# past it, so the bar keeps its column on that row.
def seq_shaft [grid: list, plan: record, row: int, centers: list] {
    let from = ($centers | get ($plan | get from))
    let to = ($centers | get ($plan | get to))
    let dashed = ($plan | get dashed)
    let filled = ($plan | get filled)
    let edge = ($plan | get -o edge | default 0)
    mut out = $grid
    if $to > $from {
        let head = ($to - 1)
        for at in ($from + 1 + $edge)..<$head {
            let step = ($head - 1 - $at)
            let ch = (if $dashed and ((($step mod 2)) == 1) { " " } else { "─" })
            $out = (grid_put $out $at $row $ch)
        }
        $out = (grid_put $out $head $row (if $filled { "▶" } else { ">" }))
    } else {
        let head = ($to + 1)
        for at in (($head + 1)..<$from) {
            let step = ($at - $head - 1)
            let ch = (if $dashed and ((($step mod 2)) == 1) { " " } else { "─" })
            $out = (grid_put $out $at $row $ch)
        }
        $out = (grid_put $out $head $row (if $filled { "◀" } else { "<" }))
    }
    $out
}

# One note row: the box's corners on the cells its plan claims, `─` between them,
# and the text centred over the dashes.
def seq_note_row [grid: list, plan: record, row: int, full: int] {
    let left = ($plan | get left)
    let right = ($plan | get right)
    mut out = (seq_put $grid $left $row "┌" $full)
    $out = (seq_put $out $right $row "┐" $full)
    for at in ($left + 1)..<$right {
        $out = (seq_put $out $at $row "─" $full)
    }
    let text = ($plan | get text)
    if $text != "" { $out = (flow_text $out $text ($plan | get start) $row false $full) }
    $out
}

# One card line as it prints: the blanks after the last drawn cell dropped, and the
# line cut to the card's width when even the tight rung's lane set stands wider
# than the card. A line that fits keeps every cell.
def seq_line_fit [line: string, width: int] {
    if $width < 1 { return "" }
    let drawn = ($line | str trim --right)
    if ($drawn | str length -g) <= $width { return $drawn }
    ($drawn | str substring -g 0..<($width)) | str trim --right
}

# One participant box on one row: its corners, the dashes either side of the label,
# and the label itself.
def seq_box_row [grid: list, label: string, center: int, padding: int, row: int, full: int] {
    let span = ($label | str length -g)
    let reach = (seq_reach $label $padding)
    let left = ($center - ($reach | get left))
    let right = ($center + ($reach | get right))
    let label_at = ($left + $padding)
    mut out = (seq_put $grid $left $row "┌" $full)
    for at in ($left + 1)..<$label_at {
        $out = (seq_put $out $at $row "─" $full)
    }
    for at in ($label_at + $span)..<$right {
        $out = (seq_put $out $at $row "─" $full)
    }
    $out = (seq_put $out $right $row "┐" $full)
    flow_text $out $label $label_at $row false $full
}

# The activation bars: `┐` where a span opens, `│` across it, `┘` where it closes, in
# the column one cell right of the lane's lifeline. They draw before the rows, so a
# message that leaves or reaches the barred lane keeps its arrowhead, and a frame
# wall crosses a bar the way it crosses a lifeline.
def seq_bars [grid: list, spans: list, centers: list, full: int] {
    mut out = $grid
    for span in $spans {
        let at = (($centers | get ($span | get lane)) + 1)
        let top = ($span | get top)
        let bottom = ($span | get bottom)
        $out = (seq_put $out $at $top "┐" $full)
        # A range counts down when its end sits below its start, so the guard keeps a
        # span of one row from writing the cell under its bottom cap.
        if $bottom > ($top + 1) {
            for row in ($top + 1)..<$bottom {
                $out = (seq_put $out $at $row "│" $full)
            }
        }
        $out = (seq_put $out $at $bottom "┘" $full)
    }
    $out
}

# The card for a sequence block: the participant boxes over their lifelines, one
# row per message in source order, each note on its own row above the message it
# precedes, the walls of every frame around the rows its members claim, and the bar
# an activation opens beside a lifeline until the message that closes it. A created
# participant's box stands on the row that first names it, and a destroyed one stops
# at the row that draws its `✕`. A block this renderer does not accept prints as it
# arrived: the parse throws at the line it rejects, and the card falls back to the
# source.
export def render_sequence [content: string, width: int] {
    let parsed = (try { parse_sequence $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let diagram = ($parsed | to json --raw | from json)
    let participants = (seq_ordered ($diagram | get participants) ($diagram | get messages))
    let lane_of = (seq_lane_of $participants)
    let body = ($diagram | get body)
    # A frame's walls are their own cells, so the lane ladder pays for one column
    # either side per level of nesting before it sizes the boxes.
    let depth = (seq_frame_depth $body)
    let lanes = (seq_lanes (seq_labels $participants) ([($width - 2 * $depth) 1] | math max))
    let padding = ($lanes | get padding)
    let centers = ($lanes | get centers | each { |center| $center + $depth })
    let created = (
        $participants
        | enumerate
        | where { |entry| ($entry | get item | get -o created | default false) }
        | each { |entry| $entry | get index }
    )
    let spans = (seq_activation_spans $body $lane_of)
    let plans = (
        seq_plans $body $created $lane_of $lanes $centers $width (
            seq_frame_extents (seq_plans $body $created $lane_of $lanes $centers $width {})
        )
    )
    let drawn = (
        1 + (if ($body | is-empty) { 0 } else { $body | each { |item| seq_entry_height $item } | math sum })
    )
    let height = ([$drawn 2] | math max)
    mut natural = (($lanes | get span) + 2 * $depth)
    for plan in $plans {
        let need = (seq_plan_reach $plan)
        let reach = ([$need $width] | math min)
        if $reach > $natural { $natural = $reach }
    }

    let bounds = (seq_lane_bounds $plans)
    mut grid = (grid_new $height $natural)
    for index in 0..<($centers | length) {
        if $index in $created { continue }
        let label = (($lanes | get labels) | get $index)
        $grid = (seq_box_row $grid $label ($centers | get $index) $padding 0 $natural)
    }
    for index in 0..<($centers | length) {
        let key = ($index | into string)
        let start = ($bounds | get starts | get -o $key | default 1)
        let stop = ($bounds | get stops | get -o $key | default ($height - 1))
        if $start > $stop { continue }
        for row in $start..=$stop {
            $grid = (grid_put $grid ($centers | get $index) $row "│")
        }
    }
    $grid = (seq_bars $grid $spans $centers $natural)

    for plan in $plans {
        let row = ($plan | get row)
        let text = ($plan | get -o text | default "")
        let kind = ($plan | get kind)
        for box in ($plan | get -o boxes | default []) {
            let lane = ($box | get lane)
            $grid = (seq_box_row $grid (($lanes | get labels) | get $lane) ($centers | get $lane) $padding $row $natural)
        }
        if $kind == "frame_top" {
            $grid = (seq_frame_row $grid $plan $row "┌" "┐" $natural)
            continue
        }
        if $kind == "frame_div" {
            $grid = (seq_frame_row $grid $plan $row "├" "┤" $natural)
            continue
        }
        if $kind == "frame_bottom" {
            $grid = (seq_frame_row $grid $plan $row "└" "┘" $natural)
            continue
        }
        if $kind == "destroy" {
            $grid = (seq_walls_put $grid $plan $row $natural)
            $grid = (seq_put $grid ($centers | get ($plan | get lane)) $row "✕" $natural)
            continue
        }
        if $kind == "note" {
            $grid = (seq_walls_put $grid $plan $row $natural)
            $grid = (seq_note_row $grid $plan $row $natural)
            continue
        }
        if $kind in ["activate" "deactivate"] {
            $grid = (seq_walls_put $grid $plan $row $natural)
            continue
        }
        # A `create` row draws no cell of its own: its box comes from the plan's
        # boxes, so only the walls of the frames it stands inside are left to draw.
        if $kind == "create" {
            $grid = (seq_walls_put $grid $plan $row $natural)
            continue
        }
        if $kind == "loop" {
            $grid = (seq_walls_put $grid $plan $row $natural)
            let hook = ($plan | get hook)
            let glyph = (if ($plan | get filled) { "▶" } else { ">" })
            $grid = (seq_put $grid $hook $row "└" $natural)
            $grid = (seq_put $grid ($hook + 1) $row "─" $natural)
            $grid = (seq_put $grid ($hook + 2) $row $glyph $natural)
            if $text != "" {
                $grid = (flow_text $grid $text ($plan | get start) $row false $natural)
            }
            continue
        }
        $grid = (seq_walls_put $grid $plan $row $natural)
        if $text != "" { $grid = (flow_text $grid $text ($plan | get start) $row false $natural) }
        $grid = (seq_walls_put $grid $plan ($row + 1) $natural)
        $grid = (seq_shaft $grid $plan ($row + 1) $centers)
    }

    $grid | each { |line| seq_line_fit ($line | str join "") $width } | str join "\n"
}