use lanes.nu *

# ─── Lifecycle ───────────────────────────────────────────────────────────────

# The rows an entry takes: a message between two lanes draws its text row and the
# shaft row below it, a message into its own lane draws its loop on one row, and
# every other entry draws one row. A `create` row is the exception at either end: a
# lane an anchored message draws takes no row of its own, because its box rides that
# message, while a lane no message names draws its box on this row and keeps the row
# under it for the lifeline the box opens.
export def seq_entry_height [item: record] {
    let kind = ($item | get kind)
    if $kind == "create" { return (if ($item | get anchored) { 0 } else { 2 }) }
    if $kind != "message" { return 1 }
    let message = ($item | get message)
    if ($message | get from) == ($message | get to) { 1 } else { 2 }
}

# The row each body entry starts on, counted from the first row under the boxes. The
# planner stamps every plan with its row from this list, so one count decides where
# every row stands.
export def seq_body_rows [body: list] {
    mut row = 1
    mut rows = []
    for item in $body {
        $rows = ($rows | append $row)
        $row = $row + (seq_entry_height $item)
    }
    $rows
}

# The activation bars a body opens: one span per activation that a later deactivation
# closes. A `+` suffix opens a bar on the row the activating arrow lands — the shaft
# row under its text — and a standalone `activate` opens it on its own row; a `-`
# suffix closes the bar on the row the deactivating message stands, and a standalone
# `deactivate` closes it on its own row. The parse has already refused a `+` or an
# `activate` with no close.
export def seq_activation_spans [body: list, lane_of: record] {
    let rows = (seq_body_rows $body)
    mut live = {}
    mut spans = []
    for entry in ($body | enumerate) {
        let item = ($entry | get item)
        let kind = ($item | get kind)
        let row = ($rows | get ($entry | get index))
        if $kind == "activate" {
            let target = ($item | get id)
            $live = ($live | upsert $target {lane: ($lane_of | get $target), top: $row})
            continue
        }
        if $kind == "deactivate" {
            let target = ($item | get id)
            let opened = ($live | get -o $target)
            if $opened == null { continue }
            $spans = ($spans | append ($opened | merge {bottom: $row}))
            $live = ($live | reject $target)
            continue
        }
        if $kind != "message" { continue }
        let message = ($item | get message)
        if ($message | get to_active) {
            let target = ($message | get to)
            $live = ($live | upsert $target {lane: ($lane_of | get $target), top: ($row + 1)})
        }
        if ($message | get from_deactivate) {
            let sender = ($message | get from)
            let opened = ($live | get -o $sender)
            if $opened == null { continue }
            $spans = ($spans | append ($opened | merge {bottom: $row}))
            $live = ($live | reject $sender)
        }
    }
    $spans
}

# Whether a lane draws a bar on this row.
export def seq_lane_barred [spans: list, lane: int, row: int] {
    $spans | any { |span|
        ($span | get lane) == $lane and $row >= ($span | get top) and $row <= ($span | get bottom)
    }
}

# The cells a lane's box claims: its label's padding either side of the lane centre.
export def seq_box_extent [labels: list, centers: list, padding: int, lane: int] {
    let reach = (seq_reach ($labels | get $lane) $padding)
    let center = ($centers | get $lane)
    {left: ($center - ($reach | get left)), right: ($center + ($reach | get right))}
}

# Where each lane's lifeline runs: a created lane starts under the box that carries
# it — the message that first names it, or the `create` row of a lane no message
# names — and a destroyed lane stops at the row that draws its `✕`. A lane with no
# answer here runs from the first row under the boxes to the card's last row.
export def seq_lane_bounds [plans: list] {
    mut starts = {}
    mut stops = {}
    for plan in $plans {
        if ($plan | get kind) == "destroy" {
            $stops = ($stops | upsert (($plan | get lane) | into string) ($plan | get row))
            continue
        }
        for box in ($plan | get -o boxes | default []) {
            let lane = (($box | get lane) | into string)
            $starts = ($starts | upsert $lane (($plan | get row) + 1))
        }
    }
    {starts: $starts, stops: $stops}
}
