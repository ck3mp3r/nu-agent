use core.nu *
use draw.nu *
use parse.nu *

# ─── sequence family ─────────────────────────────────────────────────────────

# The cells two participant boxes keep between them once the lanes have
# compacted, and the pitch two lanes stand at while the card can still spend it.
const SEQ_GUTTER = 1
const SEQ_SPACING = 12

# ─── Parse ───────────────────────────────────────────────────────────────────

# One participant declaration: the id it names and the alias it shows, or `null`
# for a statement that declares no participant.
#
# A name a block may write for a participant or a message end starts with a
# letter, a digit or `_` and never ends with `-`. That keeps mermaid's activation
# suffixes (`A->>+B:`, `A->>-B:`) out of the accepted syntax, so the family falls
# back instead of drawing an endpoint that is not one.
def seq_participant_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^participant\s+(?<id>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?:\s+as\s+(?<alias>.+))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let id = ($parsed.0 | get id)
    let alias = ($parsed.0 | get -o alias | default "" | str trim)
    {id: $id, label: (if $alias == "" { $id } else { $alias })}
}

# One message: its two ends, the arrow the block wrote, and its text. `null`
# answers a statement that names no message.
def seq_message_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<from>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?<arrow>-->>|-->|->>|->)(?<to>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?::\s*(?<text>.*))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let arrow = ($parsed.0 | get arrow)
    {
        from: ($parsed.0 | get from)
        to: ($parsed.0 | get to)
        text: ($parsed.0 | get -o text | default "" | str trim)
        dashed: ($arrow | str starts-with "--")
        filled: ($arrow | str ends-with ">>")
    }
}

# The diagram a sequence block declares: its participants in first-seen order and
# its messages in source order. `null` answers a block this renderer does not
# accept — an activation, a note, an `alt`/`loop` frame, or any other line a
# sequence block may not carry here — so the caller prints the source instead of
# a picture missing the lines it dropped.
export def parse_sequence [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { return null }
    let head = ($statements | first)
    if $head != "sequenceDiagram" and $head != "sequence" { return null }
    mut participants = []
    mut messages = []
    for statement in ($statements | skip 1) {
        let declared = (seq_participant_of $statement)
        if $declared != null {
            if not ($participants | any { |seen| ($seen | get id) == ($declared | get id) }) {
                $participants = ($participants | append $declared)
            }
            continue
        }
        let message = (seq_message_of $statement)
        if $message == null { return null }
        for name in [($message | get from) ($message | get to)] {
            if not ($participants | any { |seen| ($seen | get id) == $name }) {
                $participants = ($participants | append {id: $name, label: $name})
            }
        }
        $messages = ($messages | append $message)
    }
    if ($participants | is-empty) { return null }
    {participants: $participants, messages: $messages}
}

# ─── Layout ──────────────────────────────────────────────────────────────────

# A participant box: the label with one padding cell either side, and the cells
# between its lifeline (the label's middle) and either border.
def seq_reach [label: string] {
    let span = ($label | str length -g)
    let box = ($span + 4)
    let left = (2 + (((($span - 1) / 2)) | math floor | into int))
    {left: $left, right: ($box - 1 - $left)}
}

# The pitch between two neighbouring lanes: the room their boxes need plus the
# gutter, or the comfortable pitch while the card can pay for it.
def seq_pitches [labels: list, comfortable: bool] {
    mut pitches = []
    for index in 0..<(($labels | length) - 1) {
        let here = (seq_reach ($labels | get $index))
        let next = (seq_reach ($labels | get ($index + 1)))
        let floor = ($here | get right) + 1 + $SEQ_GUTTER + ($next | get left)
        let pitch = (if $comfortable { [$SEQ_SPACING $floor] | math max } else { $floor })
        $pitches = ($pitches | append $pitch)
    }
    $pitches
}

# Lane x: the first box's label centre, then one pitch per neighbour. A lane is
# the column its label is centred on, which is the column its lifeline draws.
def seq_centers [labels: list, comfortable: bool] {
    mut centers = [((seq_reach ($labels | first)) | get left)]
    for pitch in (seq_pitches $labels $comfortable) {
        $centers = ($centers | append (($centers | last) + $pitch))
    }
    $centers
}

# The row a lane set occupies: the last box's right border plus the cell after it.
def seq_span [labels: list, centers: list] {
    (($centers | last) + ((seq_reach ($labels | last)) | get right) + 1)
}

# A message text cut to the cells it may cross, or `""` when the row has none.
def seq_text_cut [text: string, budget: int] {
    if $budget < 2 { return "" }
    label_cut $text $budget
}

# The lanes a shared label budget buys: every label cut to it, then the compact
# spacing that cut allows.
def seq_lanes_at [labels: list, budget: int] {
    let cut = ($labels | each { |label| (label_cut $label $budget) })
    let centers = (seq_centers $cut false)
    {labels: $cut, centers: $centers, span: (seq_span $cut $centers)}
}

# The lanes for a card of this width: comfortable spacing first, then the
# compact one, and only then a shared label budget cut with `…`. The budget never
# falls below two cells, the narrowest label that still reads as a name, so four
# lanes at that floor stand wider than a narrow card: `test_sequence_four_lane_label_floor`
# pins it.
def seq_lanes [labels: list, width: int] {
    for comfortable in [true false] {
        let centers = (seq_centers $labels $comfortable)
        let span = (seq_span $labels $centers)
        if $span <= $width { return {labels: $labels, centers: $centers, span: $span} }
    }
    let longest = ($labels | each { |label| $label | str length -g } | math max)
    mut budget = ([([$longest $width] | math min) 2] | math max)
    while $budget > 2 {
        let lanes = (seq_lanes_at $labels $budget)
        if ($lanes | get span) <= $width { return $lanes }
        $budget = $budget - 1
    }
    seq_lanes_at $labels 2
}

# ─── Draw ────────────────────────────────────────────────────────────────────

# The lane order: the first message's sender sits leftmost and the rest keep the
# order the block first named them, so the first arrow is never drawn backwards.
def seq_ordered [participants: list, messages: list] {
    if ($messages | is-empty) { return $participants }
    let lead = ($messages | first | get from)
    let front = ($participants | where { |participant| ($participant | get id) == $lead })
    let rest = ($participants | where { |participant| ($participant | get id) != $lead })
    $front | append $rest
}

# The lane index each participant id answers.
def seq_lane_of [participants: list] {
    mut lane_of = {}
    for index in 0..<($participants | length) {
        $lane_of = ($lane_of | upsert (($participants | get $index) | get id) $index)
    }
    $lane_of
}

# One message prepared for drawing: the row it takes, where its text starts, and
# the arrow it draws. A message into its own lane is a loop beside the lifeline;
# any other is a shaft between two lanes, its text centred over the cells between
# them.
def seq_plans [messages: list, lane_of: record, centers: list, width: int] {
    mut plans = []
    for message in $messages {
        let from = ($lane_of | get ($message | get from))
        let to = ($lane_of | get ($message | get to))
        let arrow = {
            dashed: ($message | get dashed)
            filled: ($message | get filled)
        }
        if $from == $to {
            let start = (($centers | get $from) + 5)
            $plans = (
                $plans
                | append (
                    $arrow | merge {
                        kind: "loop"
                        lane: $from
                        start: $start
                        text: (seq_text_cut ($message | get text) ($width - $start))
                    }
                )
            )
        } else {
            let lo = ([($centers | get $from) ($centers | get $to)] | math min)
            let hi = ([($centers | get $from) ($centers | get $to)] | math max)
            let gap = ($hi - $lo - 1)
            let text = (seq_text_cut ($message | get text) $gap)
            $plans = (
                $plans
                | append (
                    $arrow | merge {
                        kind: "arrow"
                        from: $from
                        to: $to
                        start: ($lo + 1 + (((($gap - ($text | str length -g)) / 2)) | math floor | into int))
                        text: $text
                    }
                )
            )
        }
    }
    $plans
}

# One arrow between two lanes: a shaft of `─`, spaced when the block wrote the
# dashed form so the last cell before the head is always a dash, ending in the
# arrowhead beside the target's lifeline. The head points the way the message
# travels.
def seq_shaft [grid: list, plan: record, row: int, centers: list] {
    let from = ($centers | get ($plan | get from))
    let to = ($centers | get ($plan | get to))
    let dashed = ($plan | get dashed)
    let filled = ($plan | get filled)
    mut out = $grid
    if $to > $from {
        let head = ($to - 1)
        for at in ($from + 1)..<$head {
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

# One cell, written only when the card has that column. A loop beside the last
# lane has nowhere to go on a card exactly as wide as the boxes, and a clipped
# hook reads better than a crash.
def seq_put [grid: list, at: int, row: int, ch: string, full: int] {
    if $at >= $full { return $grid }
    grid_put $grid $at $row $ch
}

# The card for a sequence block: the participant boxes over their lifelines, and
# one row per message in source order. A block this renderer does not accept
# prints as it arrived.
export def render_sequence [content: string, width: int] {
    let diagram = (parse_sequence $content | to json --raw | from json)
    if $diagram == null { return (fallback_card $content $width) }
    let participants = (seq_ordered ($diagram | get participants) ($diagram | get messages))
    let lane_of = (seq_lane_of $participants)
    let lanes = (seq_lanes ($participants | get label) $width)
    let centers = ($lanes | get centers)
    let plans = (seq_plans ($diagram | get messages) $lane_of $centers $width)
    let rows = (
        $plans | each { |plan| if ($plan | get kind) == "loop" { 1 } else { 2 } }
    )
    let body = (1 + (if ($rows | is-empty) { 0 } else { $rows | math sum }))
    let height = ([$body 2] | math max)
    mut natural = ($lanes | get span)
    for plan in $plans {
        if ($plan | get kind) != "loop" { continue }
        let need = (($plan | get start) + (($plan | get text) | str length -g))
        let reach = ([$need $width] | math min)
        if $reach > $natural { $natural = $reach }
    }

    mut grid = (grid_new $height $natural)
    for index in 0..<($centers | length) {
        let center = ($centers | get $index)
        for row in 1..<$height {
            $grid = (grid_put $grid $center $row "│")
        }
        let label = (($lanes | get labels) | get $index)
        let span = ($label | str length -g)
        let left = ($center - ((seq_reach $label) | get left))
        $grid = (grid_put $grid $left 0 "┌")
        $grid = (grid_put $grid ($left + 1) 0 "─")
        $grid = (grid_put $grid ($left + 2 + $span) 0 "─")
        $grid = (grid_put $grid ($left + 3 + $span) 0 "┐")
        $grid = (flow_text $grid $label ($left + 2) 0 false $natural)
    }

    mut row = 1
    for plan in $plans {
        let text = ($plan | get text)
        if ($plan | get kind) == "loop" {
            let center = ($centers | get ($plan | get lane))
            let glyph = (if ($plan | get filled) { "▶" } else { ">" })
            $grid = (seq_put $grid ($center + 1) $row "└" $natural)
            $grid = (seq_put $grid ($center + 2) $row "─" $natural)
            $grid = (seq_put $grid ($center + 3) $row $glyph $natural)
            if $text != "" {
                $grid = (flow_text $grid $text ($plan | get start) $row false $natural)
            }
            $row = $row + 1
            continue
        }
        if $text != "" { $grid = (flow_text $grid $text ($plan | get start) $row false $natural) }
        $row = $row + 1
        $grid = (seq_shaft $grid $plan $row $centers)
        $row = $row + 1
    }

    $grid | each { |line| $line | str join "" | str trim --right } | str join "\n"
}
