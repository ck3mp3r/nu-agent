use core.nu *

# ─── pie family ──────────────────────────────────────────────────────────────

# The narrowest bar track a row draws once its track, its name and its numbers all
# fit, and the cells every row spends outside its track, its label and its numbers:
# the two brackets and the two single spaces. A width too small to afford this track
# makes the row degrade; it never draws a longer row in its place.
const PIE_TRACK_MIN = 8
const PIE_ROW_FIXED = 4

# ─── Parse ───────────────────────────────────────────────────────────────────

# The statements of a pie block: trimmed, the `%%` comments and the blanks dropped.
# A pie row is one line, so nothing is split further, and each statement keeps the
# 1-based physical line it was written on. A leading frontmatter block is dropped
# first, and the lines it took still count. The record shape is the one every family
# reads a block through.
def pie_statements_of [content: string] {
    let body = (strip_frontmatter $content)
    let dropped = (($content | lines | length) - ($body | lines | length))
    $body
    | lines
    | enumerate
    | each { |row| {line: ($row.index + 1 + $dropped), statement: ($row.item | str trim)} }
    | where { |entry|
        let statement = ($entry | get statement)
        $statement != "" and not ($statement | str starts-with "%%")
    }
}

# The title a header declares, `""` for a bare `pie`. `null` answers a header this
# renderer does not accept — `pie showData`, styling, or any other word after the
# family keyword.
def pie_title_of [header: string] {
    let parsed = (
        $header
        | parse --regex '^pie(?:\s+title(?:\s+(?<title>.*))?)?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    $parsed.0 | get -o title | default "" | str trim
}

# One row: the label it names and the value it carries, or the reason the line names
# no row. A line with no colon, an empty label, or a value that is not a number
# names no row, and so does a value below zero: a negative share scales no track.
# The reason rides the answer, so the parser names it beside the line it rejected.
def pie_row_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<label>"[^"]*"|.+?)\s*:\s*(?<value>-?[0-9]+(?:\.[0-9]+)?)$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return {why: "not a pie row"} }
    let written = ($parsed.0 | get label | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    let label = (
        if $quoted and ($written | str length) > 2 {
            $written | str substring 1..(($written | str length) - 2) | str trim
        } else if $quoted {
            ""
        } else {
            $written
        }
    )
    if $label == "" { return {why: "the label is empty"} }
    let text = ($parsed.0 | get value)
    let value = (try { $text | into float } catch { null })
    if $value == null { return {why: "the value is not a number"} }
    if $value < 0 { return {why: "the value is negative"} }
    {label: $label, value: $value, text: $text}
}

# The chart a pie block declares: its title (`""` when the header names none) and
# its rows in source order. A block this renderer does not accept throws, carrying
# the line it rejected and the reason, so the caller prints the source instead of a
# picture scaled from guessed data.
export def parse_pie [content: string] {
    let statements = (pie_statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let title = (pie_title_of $header)
    if $title == null {
        error make { msg: $"  line ($header_line): ($header)\n  why: not a pie header" }
    }
    mut rows = []
    for entry in ($statements | skip 1) {
        let statement = ($entry | get statement)
        let row = (pie_row_of $statement)
        let why = ($row | get -o why)
        if $why != null {
            error make { msg: $"  line ($entry | get line): ($statement)\n  why: ($why)" }
        }
        $rows = ($rows | append $row)
    }
    if ($rows | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no rows declared" }
    }
    {title: $title, rows: $rows}
}

# ─── Draw ────────────────────────────────────────────────────────────────────

# A text cut to a budget of graphemes, the last cell of it being `…`, so a narrow
# card still shows the start of the word it drew.
def pie_cut [text: string, budget: int] {
    let span = ($text | str length -g)
    if $span <= $budget { return $text }
    if $budget <= 1 { return "…" }
    ($text | str substring -g 0..($budget - 2)) + "…"
}

# One glyph repeated `count` times.
def pie_run [ch: string, count: int] {
    if $count <= 0 { return "" }
    (0..<$count | each { |_| $ch } | str join "")
}

# The percent a row holds of the sum, floored, so the drawn shares never add past
# a hundred.
def pie_pct [row: record, sum: float] {
    let value = ($row | get value)
    if $sum <= 0 { return 0 }
    ((($value * 100) / $sum) | math floor | into int)
}

# The percent in its parentheses: the widest form of a row's derived share.
def pie_tail [row: record, sum: float] {
    " (" + ((pie_pct $row $sum) | into string) + "%)"
}

# The numbers a row spends: the value as written and its percent of the sum.
def pie_numbers [row: record, sum: float] {
    ($row | get text) + (pie_tail $row $sum)
}

# The numbers cut to the cells a card has left. The percent is derived from the
# values, so it yields before the value as written does: it closes the row while it
# fits beside one cut cell of the value, then loses its space, then its parentheses,
# then goes, leaving the value the whole budget, cut with `…`. Percent presence is
# not monotonic in the width: each row takes the widest form its own cells afford,
# so the percent jumps rather than stepping as the card widens — present at 21,
# absent at 22, present again at 23.
def pie_numbers_cut [row: record, sum: float, budget: int] {
    let text = ($row | get text)
    let tail = (pie_tail $row $sum)
    let pct = ((pie_pct $row $sum) | into string)
    if ($text | str length -g) + ($tail | str length -g) <= $budget {
        return ($text + $tail)
    }
    mut shown = (pie_cut $text $budget)
    for form in [$tail ("(" + $pct + "%)") ($pct + "%")] {
        let room = ($budget - ($form | str length -g))
        if $room >= 1 and ($text | str length -g) > $room {
            $shown = ((pie_cut $text $room) + $form)
            break
        }
    }
    $shown
}

# The track one value fills: `▮` for every whole cell of its share, the rest of the
# track blank. A value of zero fills nothing and still names its row.
def pie_track [row: record, sum: float, cells: int] {
    let value = ($row | get value)
    let filled = (if $sum <= 0 { 0 } else { ((($cells * $value) / $sum) | math floor | into int) })
    (pie_run "▮" $filled) + (pie_run " " ($cells - $filled))
}

# One drawn bar row: the bracketed track, the label, and the numbers.
def pie_bar [row: record, sum: float, label: string, number: string, cells: int] {
    "[" + (pie_track $row $sum $cells) + "] " + $label + " " + $number
}

# A row too narrow for a track, a name and a number: the picture survives longest, so
# the track takes what the name and the value's one cut cell leave. Below a single
# track cell the brackets go with it, and the name keeps the width it was given.
def pie_line_tiny [row: record, sum: float, width: int] {
    let track = ($width - $PIE_ROW_FIXED - 2)
    if $track >= 1 {
        return (pie_bar $row $sum "…" "…" $track)
    }
    let written = ($row | get label)
    if $width >= 3 {
        return ((pie_cut $written ($width - 2)) + " …")
    }
    pie_cut $written $width
}

# One bar row at this width: the track takes what the label and the numbers leave,
# never less than the minimum, and a card too narrow for all three degrades its parts
# instead of drawing past the width it was given.
#
# The ladder runs derived before written. The percent is derived, so it yields first
# (pie_numbers_cut): it closes the row while it fits beside one cut cell of the value,
# then loses its space, then its parentheses, then goes. A name the width cannot hold
# whole leaves the numbers their floor and is cut with `…`; the value as written is
# the last data part to go. A card too narrow for a track, a name and a number drops
# the track next (pie_line_tiny).
def pie_line [row: record, sum: float, width: int] {
    let written = ($row | get label)
    let number = (pie_numbers $row $sum)
    let room = ($width - ($written | str length -g) - ($number | str length -g) - $PIE_ROW_FIXED)
    if $room >= $PIE_TRACK_MIN {
        return (pie_bar $row $sum $written $number $room)
    }
    let available = ($width - $PIE_TRACK_MIN - $PIE_ROW_FIXED)
    if $available < 2 {
        return (pie_line_tiny $row $sum $width)
    }
    let parts = (
        if $available > ($written | str length -g) {
            {label: $written, number: (pie_numbers_cut $row $sum ($available - ($written | str length -g)))}
        } else {
            let budget = ([($available - ((pie_tail $row $sum | str length -g) + 1)) 1] | math max)
            let label = (pie_cut $written ([$budget ($written | str length -g)] | math min))
            let left = ($available - ($label | str length -g))
            let shown = (
                if ($number | str length -g) <= $left { $number } else { pie_numbers_cut $row $sum $left }
            )
            {label: $label, number: $shown}
        }
    )
    let track = ($width - $PIE_ROW_FIXED - ($parts.label | str length -g) - ($parts.number | str length -g))
    pie_bar $row $sum $parts.label $parts.number ([$track $PIE_TRACK_MIN] | math max)
}

# The card for a pie block: the title line when the header declares one, then one
# bar row per entry in source order, each scaled to the value sum. A block this
# renderer does not accept prints as it arrived. The title line obeys the row's
# contract: its seven-cell prefix is presentation, so a card narrower than the prefix
# draws the title alone, cut with `…`, and at width 1 one `…` is the line.
export def render_pie [content: string, width: int] {
    let parsed = (try { parse_pie $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let chart = ($parsed | to json --raw | from json)
    let rows = ($chart | get rows)
    let sum = ($rows | each { |row| $row | get value } | math sum)
    let bars = ($rows | each { |row| pie_line $row $sum $width })
    let title = ($chart | get title)
    if $title == "" { return ($bars | str join "\n") }
    let prefix = "Title: "
    let room = ($width - ($prefix | str length -g))
    let line = (
        if $room >= 1 { $prefix + (pie_cut $title $room) } else { pie_cut $title $width }
    )
    ($bars | prepend $line | str join "\n")
}
