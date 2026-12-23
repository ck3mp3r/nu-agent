# The timeline family: a period grid — one column per period, its header box over the
# event rows the period carries — on the walls, corners and run glyphs the drawer
# already has. `title` and `section` lines accept and draw nothing this round, and a
# colour statement rejects.
use core.nu *
use grammar *
use ladder.nu [flow_line_fit]
use draw.nu *

# The statement keywords outside this round's timeline body: a line that opens with one
# rejects under the family rather than reading as a period.
const TIMELINE_FOREIGN = ["classDef" "class" "style" "linkStyle"]

# The record a timeline block declares: its periods in declaration order, each with the
# event rows written on its line, split on `:` and trimmed. Every reject names the
# statement as written, its physical line, and the family the header declared.
export def parse_timeline [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    if $header != "timeline" {
        error make { msg: $"  line ($header_line): ($header | split row ' ' | first)\n  why: unknown family" }
    }
    mut periods = []
    for entry in ($statements | skip 1) {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        if $statement == "title" or ($statement | str starts-with "title ") { continue }
        if $statement == "section" or ($statement | str starts-with "section ") { continue }
        if ($statement | str starts-with ":") {
            error make { msg: $"  line ($line): ($statement)\n  why: the period is missing before the :" }
        }
        if (($statement | split row " " | first) in $TIMELINE_FOREIGN) {
            error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable timeline statement" }
        }
        let parts = ($statement | split row ":" | each { |one| $one | str trim })
        let events = (($parts | skip 1) | where { |one| $one != "" })
        $periods = ($periods | append {period: ($parts | first), events: $events})
    }
    if ($periods | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no nodes declared" }
    }
    {periods: $periods}
}

# The longest line one period's column carries, its period text or any of its events.
def timeline_longest [plan: record] {
    mut longest = 1
    for column in ($plan | get periods) {
        for text in ([($column | get period)] | append ($column | get events)) {
            let span = ($text | str length -g)
            if $span > $longest { $longest = $span }
        }
    }
    $longest
}

# The span one period's column band draws at the label budget `cut`: its longest line and
# a blank either side, never narrower than the narrowest box body.
def timeline_span [column: record, cut: int] {
    let texts = ([($column | get period)] | append ($column | get events))
    let longest = (
        $texts
        | each { |text| (label_cut $text $cut) | str length -g }
        | append 1
        | math max
    )
    let body = ([($longest + 2) $FLOW_BODY_MIN] | math max)
    $body + 2
}

# One card's lines at the label budget `cut`: the period columns left to right, one blank
# between bands, each band as wide as the longest line its own column carries, the period
# in a header box over the walls and plain text rows of the events the column declares,
# the walls closed past its last event row.
def timeline_lines [plan: record, cut: int] {
    let columns = (($plan | get periods) | each { |one| timeline_span $one $cut })
    let total = (($columns | math sum) + (($columns | length) - 1))
    let height = (
        $plan
        | get periods
        | each { |one| if (($one | get events) | is-empty) { 3 } else { 4 + (($one | get events) | length) } }
        | math max
    )
    mut grid = (grid_new $height $total)
    mut left = 0
    for column in ($plan | get periods) {
        let span = (timeline_span $column $cut)
        let last = ($left + $span - 1)
        let events = ($column | get events)
        $grid = (flow_box $grid $left 0 $span (label_cut ($column | get period) ($span - 4)) "square" false $total)
        if not ($events | is-empty) {
            for event in ($events | enumerate) {
                let y = 3 + ($event | get index)
                $grid = (grid_put $grid $left $y "│")
                $grid = (grid_put $grid $last $y "│")
                $grid = (flow_text $grid (label_cut ($event | get item) ($span - 4)) ($left + 2) $y false $total)
            }
            let bottom = (3 + ($events | length))
            for at in 1..<($span - 1) {
                $grid = (grid_put $grid ($left + $at) $bottom "─")
            }
            $grid = (grid_put $grid $left $bottom "└")
            $grid = (grid_put $grid $last $bottom "┘")
        }
        $left = ($left + $span + 1)
    }
    mut out = ($grid | each { |row| $row | str join "" | str trim --right })
    while (($out | length) > 0) and (($out | last) == "") {
        $out = ($out | drop 1)
    }
    $out
}

# Whether every line of a drawing fits the card after its trailing blanks drop.
def timeline_lines_fit [lines: list, width: int] {
    $lines | all { |row| ($row | str trim --right | str length -g) <= $width }
}

# The card for a timeline block: the label budget shrunk until the drawing fits the card,
# every line held to the width, and the verbatim source for a block this renderer does
# not accept — the parse throws at the line it rejects.
export def render_timeline [content: string, width: int] {
    let parsed = (try { parse_timeline $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let plan = ($parsed | to json --raw | from json)
    mut cut = (timeline_longest $plan)
    mut lines = (timeline_lines $plan $cut)
    while (not (timeline_lines_fit $lines $width)) and $cut > 1 {
        $cut = $cut - 1
        $lines = (timeline_lines $plan $cut)
    }
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
