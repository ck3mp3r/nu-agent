# The gitgraph family: commits drawn on branch rails in commit order — a row per
# branch, a column per commit or merge event, with the elbows a branch and a merge join
# their rails by — on the run and joint glyphs the drawer already has.
use core.nu *
use grammar *
use ladder.nu [flow_line_fit]
use draw.nu *

# The `id: "…"` an attribute list names, or `""` where it names none.
def gitgraph_attr [attrs: string, name: string] {
    let parsed = ($attrs | parse --regex ($name + ':\s*"(?<text>[^"]*)"') | to json --raw | from json)
    if ($parsed | is-empty) { return "" }
    $parsed.0 | get text
}

# Whether every attribute of one statement is a `key: value` pair of the keys the
# statement kind accepts: `id` and `tag` carry text, `type` and `order` take a word or a
# number, and the accepted-and-ignored pair stays out of the card. `false` answers any
# other text on the line, and any key outside the kind's own list.
def gitgraph_attrs_ok [attrs: string, keys: list] {
    mut rest = ($attrs | str trim)
    for key in $keys {
        let pattern = (if ($key in ["id" "tag"]) { $key + ':\s*"[^"]*"' } else { $key + ':\s*\S+' })
        $rest = ($rest | str replace --all --regex $pattern "" | str trim)
    }
    $rest == ""
}

# The record a gitgraph block declares: its branches in first-seen order — `main`
# first, each with the column its rail starts at and the last column it reaches — and
# its commit and merge events in declaration order, one per column. Every reject names
# the statement as written, its physical line, and the family the header declared.
export def parse_gitgraph [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let header = ($statements | first | get statement)
    let header_line = ($statements | first | get line)
    let family = ($header | split row " " | first)
    if ($family != "gitGraph") and ($family != "gitgraph") {
        error make { msg: $"  line ($header_line): ($family)\n  why: unknown family" }
    }
    let body = (($statements | skip 1) | to json --raw | from json)
    mut names = ["main"]
    mut starts = {"main": 0}
    mut ends = {"main": 0}
    mut current = "main"
    mut events = []
    for entry in $body {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        let col = ($events | length)
        if $statement == "commit" or ($statement | str starts-with "commit ") {
            let attrs = (if ($statement | str length) > 6 { $statement | str substring 7.. | str trim } else { "" })
            if not (gitgraph_attrs_ok $attrs ["id" "tag" "type" "order"]) {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            $ends = ($ends | upsert $current ([($ends | get $current) $col] | math max))
            $events = (
                $events
                | append {col: $col, branch: $current, kind: "commit", from: "", id: (gitgraph_attr $attrs "id"), tag: (gitgraph_attr $attrs "tag")}
            )
            continue
        }
        let opened = ($statement | parse --regex '^branch\s+(?<name>[A-Za-z0-9_.\-]+)$' | to json --raw | from json)
        if not ($opened | is-empty) {
            let name = ($opened.0 | get name)
            if ($name in $names) {
                error make { msg: $"  line ($line): ($statement)\n  why: the branch ($name) is declared twice" }
            }
            $names = ($names | append $name)
            $starts = ($starts | upsert $name $col)
            $ends = ($ends | upsert $name $col)
            $ends = ($ends | upsert $current ([($ends | get $current) $col] | math max))
            $current = $name
            continue
        }
        let switched = ($statement | parse --regex '^checkout\s+(?<name>[A-Za-z0-9_.\-]+)$' | to json --raw | from json)
        if not ($switched | is-empty) {
            let name = ($switched.0 | get name)
            if not ($name in $names) {
                error make { msg: $"  line ($line): ($statement)\n  why: the branch ($name) is not declared" }
            }
            $current = $name
            continue
        }
        let merged = ($statement | parse --regex '^(?<kw>merge)\s+(?<name>[A-Za-z0-9_.\-]+)(?:\s+(?<attrs>.+))?$' | to json --raw | from json)
        if not ($merged | is-empty) {
            let name = ($merged.0 | get name)
            let attrs = ($merged.0 | get -o attrs | default "" | str trim)
            if not (gitgraph_attrs_ok $attrs ["id"]) {
                error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
            }
            if not ($name in $names) {
                error make { msg: $"  line ($line): ($statement)\n  why: the branch ($name) is not declared" }
            }
            $ends = ($ends | upsert $current ([($ends | get $current) $col] | math max))
            $ends = ($ends | upsert $name ([($ends | get $name) $col] | math max))
            $events = (
                $events
                | append {col: $col, branch: $current, kind: "merge", from: $name, id: (gitgraph_attr $attrs "id"), tag: ""}
            )
            continue
        }
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    let starts = $starts
    let ends = $ends
    if ($events | is-empty) {
        error make { msg: $"  line ($header_line): ($header)\n  why: no nodes declared" }
    }
    let branches = (
        $names
        | enumerate
        | each { |one| {name: ($one | get item), row: ($one | get index), start: ($starts | get ($one.item)), end: ($ends | get ($one.item))} }
    )
    {branches: $branches, events: $events}
}

# The longest id or tag an event carries.
def gitgraph_longest [plan: record] {
    mut longest = 1
    for event in ($plan | get events) {
        for text in [($event | get id) ($event | get tag)] {
            let span = ($text | str length -g)
            if $span > $longest { $longest = $span }
        }
    }
    $longest
}

# The column pitch the labels need at the budget `cut`: a dot's column, a blank, then the
# label the column carries.
def gitgraph_pitch [plan: record, cut: int] {
    mut pitch = 4
    for event in ($plan | get events) {
        for text in [($event | get id) ($event | get tag)] {
            let span = ((label_cut $text $cut) | str length -g)
            if ($span + 3) > $pitch { $pitch = $span + 3 }
        }
    }
    $pitch
}

# One card's lines at the label budget `cut`: a row block per branch (the label row, the
# rail row, the tag row, a blank), a column per event, the rail runs, the dots and the
# elbows a branch and a merge join their rails by.
def gitgraph_lines [plan: record, cut: int] {
    let branches = ($plan | get branches)
    let events = ($plan | get events)
    let pitch = (gitgraph_pitch $plan $cut)
    let total = ([((($events | length) - 1) * $pitch + $pitch) 1] | math max)
    let height = ([((($branches | length) - 1) * 4 + 3) 1] | math max)
    mut grid = (grid_new $height $total)
    let rail_row = {|name| (($branches | where { |one| ($one | get name) == $name } | first | get row) * 4) + 1}
    for branch in $branches {
        let y = (($branch | get row) * 4) + 1
        for x in ((($branch | get start) * $pitch)..=(($branch | get end) * $pitch)) {
            if $x < $total { $grid = (grid_put $grid $x $y "─") }
        }
    }
    for event in $events {
        let x = (($event | get col) * $pitch)
        let y = (do $rail_row ($event | get branch))
        let room = ($pitch - 3)
        let id = (label_cut ($event | get id) $room)
        let tag = (label_cut ($event | get tag) $room)
        if $id != "" { $grid = (flow_text $grid $id ($x + 2) ($y - 1) false $total) }
        if $tag != "" { $grid = (flow_text $grid $tag ($x + 2) ($y + 1) false $total) }
        $grid = (grid_put $grid $x $y "●")
    }
    for branch in ($branches | skip 1) {
        let x = (($branch | get start) * $pitch)
        let y = (($branch | get row) * 4) + 1
        let parent = (gitgraph_parent_of $plan ($branch | get name))
        let py = (do $rail_row $parent)
        $grid = (gitgraph_elbow $grid $x $py $y (($plan | get branches | where { |one| ($one | get name) == $parent } | first | get end) > ($branch | get start)))
    }
    for event in ($events | where { |one| ($one | get kind) == "merge" }) {
        let x = (($event | get col) * $pitch)
        let y = (do $rail_row ($event | get branch))
        let fy = (do $rail_row ($event | get from))
        $grid = (gitgraph_elbow $grid $x $fy $y false)
    }
    mut out = ($grid | each { |row| $row | str join "" | str trim --right })
    while (($out | length) > 0) and (($out | last) == "") {
        $out = ($out | drop 1)
    }
    $out
}

# The elbow one rail joins another by at column `x`: the joint on the row the run
# leaves, the vertical cells between, and the corner on the row it reaches (a dot the
# rail carries at that column stands in its place).
def gitgraph_elbow [grid: list, x: int, from_y: int, to_y: int, through: bool] {
    mut out = $grid
    if $from_y == $to_y { return $out }
    let down = ($to_y > $from_y)
    let joint = (
        if $down {
            if $through { "┬" } else { "┐" }
        } else {
            if $through { "┴" } else { "┘" }
        }
    )
    $out = (grid_put $out $x $from_y $joint)
    let lo = ([$from_y $to_y] | math min)
    let hi = ([$from_y $to_y] | math max)
    for row in ($lo + 1)..<$hi {
        $out = (grid_put $out $x $row "│")
    }
    let held = ($out | get $to_y | get $x)
    if $held == "─" {
        $out = (grid_put $out $x $to_y (if $down { "└" } else { "┌" }))
    }
    $out
}

# The branch a branch was opened from: the branch whose rail spans its start column one
# row above it, and `main` where none does.
def gitgraph_parent_of [plan: record, name: string] {
    let held = ($plan | get branches | where { |one| ($one | get name) == $name } | first)
    let candidates = (
        $plan
        | get branches
        | where { |one| ($one | get row) < ($held | get row) and ($one | get start) <= ($held | get start) and ($one | get end) >= ($held | get start) }
    )
    if ($candidates | is-empty) { return "main" }
    $candidates | last | get name
}

# Whether every line of a drawing fits the card after its trailing blanks drop.
def gitgraph_lines_fit [lines: list, width: int] {
    $lines | all { |row| ($row | str trim --right | str length -g) <= $width }
}

# The card for a gitgraph block: the label budget shrunk until the drawing fits the
# card, every line held to the width, and the verbatim source for a block this renderer
# does not accept — the parse throws at the line it rejects.
export def render_gitgraph [content: string, width: int] {
    let parsed = (try { parse_gitgraph $content } catch { null })
    if ($parsed == null) { return (fallback_card $content $width) }
    let plan = ($parsed | to json --raw | from json)
    mut cut = (gitgraph_longest $plan)
    mut lines = (gitgraph_lines $plan $cut)
    while (not (gitgraph_lines_fit $lines $width)) and $cut > 1 {
        $cut = $cut - 1
        $lines = (gitgraph_lines $plan $cut)
    }
    $lines | each { |row| flow_line_fit $row $width } | str join "\n"
}
