use ../core.nu *

# The cells two participant boxes keep between them once the lanes have
# compacted, and the pitch two lanes stand at while the card can still spend it.
const SEQ_GUTTER = 1
const SEQ_SPACING = 12

# The cells a box keeps either side of its label: two while the card can pay for
# them, and one on the tight rung, the last rung before the card is clipped.
const SEQ_PADDING = 2
const SEQ_PADDING_TIGHT = 1

# ─── Layout ──────────────────────────────────────────────────────────────────

# A participant box: the label with its padding either side, and the cells between
# its lifeline (the label's middle) and either border.
export def seq_reach [label: string, padding: int] {
    let span = ($label | str length -g)
    let box = ($span + 2 * $padding)
    let left = ($padding + (((($span - 1) / 2)) | math floor | into int))
    {left: $left, right: ($box - 1 - $left)}
}

# The pitch between two neighbouring lanes: the room their boxes need plus the
# gutter, or the comfortable pitch while the card can pay for it.
def seq_pitches [labels: list, comfortable: bool, padding: int] {
    mut pitches = []
    for index in 0..<(($labels | length) - 1) {
        let here = (seq_reach ($labels | get $index) $padding)
        let next = (seq_reach ($labels | get ($index + 1)) $padding)
        let floor = ($here | get right) + 1 + $SEQ_GUTTER + ($next | get left)
        let pitch = (if $comfortable { [$SEQ_SPACING $floor] | math max } else { $floor })
        $pitches = ($pitches | append $pitch)
    }
    $pitches
}

# Lane x: the first box's label centre, then one pitch per neighbour. A lane is
# the column its label is centred on, which is the column its lifeline draws.
def seq_centers [labels: list, comfortable: bool, padding: int] {
    mut centers = [((seq_reach ($labels | first) $padding) | get left)]
    for pitch in (seq_pitches $labels $comfortable $padding) {
        $centers = ($centers | append (($centers | last) + $pitch))
    }
    $centers
}

# The row a lane set occupies: the last box's right border plus the cell after it.
def seq_span [labels: list, centers: list, padding: int] {
    (($centers | last) + ((seq_reach ($labels | last) $padding) | get right) + 1)
}

# A lane set as the card draws it: the labels it shows, the column each is centred
# on, the row they occupy, and the padding their boxes keep.
def seq_lane_set [labels: list, centers: list, padding: int] {
    {
        labels: $labels
        centers: $centers
        span: (seq_span $labels $centers $padding)
        padding: $padding
    }
}

# A message text cut to the cells it may cross, or `""` when the row has none.
export def seq_text_cut [text: string, budget: int] {
    if $budget < 2 { return "" }
    label_cut $text $budget
}

# The label a tight box shows: the name's first cell. `label_cut` cannot reach one
# cell — its cut always keeps a character beside the `…` — and on the tight rung
# that one cell is what tells two names apart, which a bare `…` never would.
def seq_tight_labels [labels: list] {
    $labels | each { |label| $label | str substring -g 0..<1 }
}

# The lanes a shared label budget buys: every label cut to it, then the compact
# spacing that cut allows.
def seq_lanes_at [labels: list, budget: int, padding: int] {
    let cut = ($labels | each { |label| (label_cut $label $budget) })
    seq_lane_set $cut (seq_centers $cut false $padding) $padding
}

# The lanes for a card of this width, degraded in order: comfortable spacing,
# then the compact one, then a shared label budget cut with `…` down to two cells.
# The budget never falls below two, the narrowest label that still reads as a name,
# so the compact rung's floor is `7N - 1` cells — wider than a narrow card. Below
# that floor the tight rung spends the padding too: one cell either side of a
# one-character label, which is `4N - 1` cells, so two lanes fit a width of seven.
# A card narrower than the tight rung still draws: it takes the tight lanes, and
# `render_sequence` clips every line to the width.
export def seq_lanes [labels: list, width: int] {
    for comfortable in [true false] {
        let centers = (seq_centers $labels $comfortable $SEQ_PADDING)
        let lanes = (seq_lane_set $labels $centers $SEQ_PADDING)
        if ($lanes | get span) <= $width { return $lanes }
    }
    let longest = ($labels | each { |label| $label | str length -g } | math max)
    mut budget = ([([$longest $width] | math min) 2] | math max)
    while $budget > 2 {
        let lanes = (seq_lanes_at $labels $budget $SEQ_PADDING)
        if ($lanes | get span) <= $width { return $lanes }
        $budget = $budget - 1
    }
    let compact = (seq_lanes_at $labels 2 $SEQ_PADDING)
    if ($compact | get span) <= $width { return $compact }
    let tight = (seq_tight_labels $labels)
    seq_lane_set $tight (seq_centers $tight false $SEQ_PADDING_TIGHT) $SEQ_PADDING_TIGHT
}

# The lane order: the first message's sender sits leftmost and the rest keep the
# order the block first named them, so the first arrow is never drawn backwards.
export def seq_ordered [participants: list, messages: list] {
    if ($messages | is-empty) { return $participants }
    let lead = ($messages | first | get from)
    let front = ($participants | where { |participant| ($participant | get id) == $lead })
    let rest = ($participants | where { |participant| ($participant | get id) != $lead })
    $front | append $rest
}

# The label each box shows: an `actor` declaration carries the one-cell `☺` face
# before its name, so the face is part of the label the lane ladder sizes.
export def seq_labels [participants: list] {
    $participants
    | each { |participant|
        let label = ($participant | get label)
        if ($participant | get -o actor | default false) { "☺ " + $label } else { $label }
    }
}

# The lane index each participant id answers.
export def seq_lane_of [participants: list] {
    mut lane_of = {}
    for index in 0..<($participants | length) {
        $lane_of = ($lane_of | upsert (($participants | get $index) | get id) $index)
    }
    $lane_of
}