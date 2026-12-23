use parse.nu *
use draw.nu *
use rows-lr.nu *
use rows-tb *
use core.nu *

# Whether every row of a layout fits the card. A row is measured in graphemes,
# the unit the layout places its cells in, and after its trailing blanks drop.
def flow_rows_fit [rows: list, width: int] {
    $rows | all { |row| ($row | str trim --right | str length -g) <= $width }
}

# The same graph with every label, every note text and every container title cut to
# the budget. A title rides its box's top wall, so it takes the same cut the boxes do
# when the level has to shrink, and a note row is cut with the label it stands beside.
def flow_relabel [graph: record, budget: int] {
    let nodes = (
        $graph
        | get nodes
        | each { |node| $node | upsert label (label_cut ($node | get label) $budget) }
        | to json --raw
        | from json
    )
    let graph = ($graph | update nodes $nodes)
    let graph = (flow_noted_cut $graph $budget)
    let clusters = ($graph | get -o clusters | default [])
    if ($clusters | is-empty) { return $graph }
    let cut = (
        $clusters
        | each { |cluster|
            $cluster | upsert title (
                label_cut ($cluster | get -o title | default ($cluster | get id)) $budget
            )
        }
        | to json --raw
        | from json
    )
    $graph | upsert clusters $cut
}

# The graph record with its note texts cut to the budget. A note row is drawn to the
# width its band gives it, so the ladder shortens it with the labels it stands beside
# instead of letting the whole card be clipped.
def flow_noted_cut [graph: record, budget: int] {
    let notes = ($graph | get -o notes | default [])
    if ($notes | is-empty) { return $graph }
    let cut = (
        $notes
        | each { |note| $note | upsert text (label_cut ($note | get text) $budget) }
        | to json --raw
        | from json
    )
    $graph | upsert notes $cut
}

# The longest label, container title or note text, in graphemes, the vertical layout
# may keep and still fit the width. One budget serves every box, every wall and every
# note row, shrunk until the widest layer fits; `…` is one cell of the budget and one
# character always survives. The ladder stops at two cells while that layer still
# fits and drops to one when it does not, so a fan the two-cell cut cannot hold
# spends the last of every label: `test_flowchart_tb_fan_label_floor` pins the
# two-cell rung at its width.
def flow_label_budget [graph: record, width: int] {
    let labels = ($graph | get nodes | get label | each { |label| $label | str length -g })
    let titles = (
        $graph | get -o clusters | default [] | each { |cluster|
            ($cluster | get -o title | default ($cluster | get id)) | str length -g
        }
    )
    let notes = (
        $graph | get -o notes | default [] | each { |note| ($note | get text) | str length -g }
    )
    let longest = (($labels | append $titles | append $notes) | math max)
    mut budget = ([([($longest - 1) $width] | math min) 2] | math max)
    while $budget > 2 {
        if (flow_rows_fit (flow_rows_tb (flow_relabel $graph $budget) false) $width) {
            return $budget
        }
        $budget = $budget - 1
    }
    let compact = (flow_relabel $graph 2)
    if (flow_rows_fit (flow_rows_tb $compact false) $width) { return 2 }
    1
}

# Every container's card, drawn innermost first: the inner layout runs at the
# level's budget — the enclosing width minus the walls and padding it spends —
# through the standing direction ladders, so a card that does not fit shrinks its
# gutter, relabels, or turns vertical before it is drawn. The container's title is
# cut to that same budget before the box is sized, so the wall never grows past
# the width the level was given. The card rides the record the enclosing layout
# embeds.
export def flow_cluster_cards [graph: record, width: int] {
    let clusters = ($graph | get -o clusters | default [])
    if ($clusters | is-empty) { return $graph }
    let budget = ([($width - 6) 2] | math max)
    mut done = []
    for cluster in $clusters {
        let title = (label_cut ($cluster | get -o title | default ($cluster | get id)) $budget)
        let sub = (flow_cluster_cards $cluster $budget)
        let dir = ($cluster | get -o dir | default "TB")
        let card = (
            if (($sub | get nodes) | is-empty) {
                []
            } else {
                match $dir {
                    "LR" => (flow_rows_horizontal $sub false $budget)
                    "RL" => (flow_rows_horizontal $sub true $budget)
                    "BT" => (flow_rows_vertical $sub true $budget)
                    _ => (flow_rows_vertical $sub false $budget)
                }
            }
        )
        $done = ($done | append ($sub | upsert title $title | upsert card $card))
    }
    $graph | upsert clusters $done
}

# A horizontal flow that cannot fit its card. The channel between two columns is
# the first thing to go — down the rungs from its own depth to two, one and none;
# when even the tight row is too wide the whole block turns vertical, and a label
# that still cannot fit its box is cut with `…`.
def flow_rows_horizontal [graph: record, flip: bool, width: int, channel: int = $FLOW_GUTTER] {
    for gutter in (flow_channel_rungs $channel) {
        let rows = (flow_rows_lr $graph $flip $gutter)
        if (flow_rows_fit $rows $width) { return $rows }
    }
    flow_rows_vertical $graph false $width $channel
}

# The channel depths the fit ladder tries in turn: the depth the family asked for,
# then the landed two, one and none. A channel already at the landed two falls
# straight to one, so the default ladder reads 2 → 1 → 0 as it always has.
def flow_channel_rungs [channel: int] {
    if $channel == $FLOW_GUTTER { return [$FLOW_GUTTER 1 0] }
    [$channel $FLOW_GUTTER 1 0]
}

# A vertical flow that cannot fit its card. A mirror keeps every width, so the
# fit is measured on the rows drawn one way and answers both; a drawing too wide
# for the card is refitted (see `flow_refit`), and a refitted drawing that still
# does not fit closes the bands up: the channel falls down the rungs from its own
# depth to two, one and none. No rung fits only when the bands are wider than the
# card on their own, so the tightest bands are answered and the card is clipped to
# the width.
def flow_rows_vertical [graph: record, flip: bool, width: int, channel: int = $FLOW_GUTTER] {
    let rows = (flow_rows_tb $graph false $channel)
    if (flow_rows_fit $rows $width) {
        if $flip { return (flow_rows_tb $graph true $channel) }
        return $rows
    }
    let fitted = (flow_refit $graph $width)
    for gutter in (flow_channel_rungs $channel) {
        let rows = (flow_rows_tb $fitted false $gutter)
        if (flow_rows_fit $rows $width) {
            if $flip { return (flow_rows_tb $fitted true $gutter) }
            return $rows
        }
    }
    if $flip { return (flow_rows_tb $fitted true 0) }
    flow_rows_tb $fitted false 0
}

# The graph that fits `width`, or the narrowest this ladder can reach. The labels
# and container titles are cut to the budget the widest layer can keep; for a
# plain graph that is the whole ladder. A container's card is baked once at the
# budget it was handed, so an enclosing pass that needs a narrower card re-runs
# the card pass at each smaller width until the rows fit.
def flow_refit [graph: record, width: int] {
    let cut = (flow_relabel $graph (flow_label_budget $graph $width))
    if (($cut | get -o clusters | default []) | is-empty) { return $cut }
    mut out = $cut
    mut at = $width
    while $at >= 2 {
        let candidate = (flow_cluster_cards $cut $at)
        $out = $candidate
        if (flow_rows_fit (flow_rows_tb $candidate false) $width) { return $candidate }
        $at = $at - 1
    }
    $out
}

# One card line as it prints: the blanks after the last drawn cell dropped, and the
# line cut to the card's width when even the tightest drawing stands wider than
# the card. A line that fits keeps every cell.
export def flow_line_fit [line: string, width: int] {
    if $width < 1 { return "" }
    let drawn = ($line | str trim --right)
    if ($drawn | str length -g) <= $width { return $drawn }
    ($drawn | str substring -g 0..<($width)) | str trim --right
}

# The card for a flowchart-family block: the direction's layered layout, its
# mirror for the direction that flows the other way, the width ladder when the
# drawing does not fit — the label budget, the band gutters, then the clip that
# holds every line to the width — and the verbatim source for a block this
# renderer does not accept: the parse throws at the line it rejects, and the card
# falls back to the source.
export def render_flowchart [content: string, width: int] {
    let parsed = (try { parse_flowchart $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let graph = ($parsed | to json --raw | from json)
    let graph = (flow_cluster_cards $graph $width)
    let dir = ($graph | get dir)
    let rows = (
        match $dir {
            "LR" => (flow_rows_horizontal $graph false $width)
            "RL" => (flow_rows_horizontal $graph true $width)
            "TB" => (flow_rows_vertical $graph false $width)
            _ => (flow_rows_vertical $graph true $width)
        }
    )
    $rows | each { |row| flow_line_fit $row $width } | str join "\n"
}
