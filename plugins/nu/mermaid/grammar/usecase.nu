# The usecase family's statement translation: the two declarations the usecase
# vocabulary adds rewrite into the flowchart statements the engine already reads,
# and every other statement passes through untouched, so a later flow reject names
# the statement as written.

# The container a `systemBoundary` header opens: the `subgraph` header the tree
# reader pairs with `end`, carrying the id and the title as written. `null` answers
# a statement that opens no boundary, a malformed one included — it passes through
# and the flow grammar rejects it under the declared family.
def usecase_boundary_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^systemBoundary\s+(?<id>[A-Za-z0-9_.\-]+)(?<title>\s*\[[^\]]*\])?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let title = ($parsed.0 | get -o title | default "")
    {statement: ("subgraph " + ($parsed.0 | get id) + $title)}
}

# The node an `actor` declaration names: the square box the flow grammar draws for
# an id, labelled with the text behind `as` when the declaration carries one. The
# text is quoted or bare, the quotes stripped the way a container title's are, and
# a declaration whose text is empty answers `null` so it passes through unread.
def usecase_actor_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^actor\s+(?<id>[A-Za-z0-9_.\-]+)(?:\s+as\s+(?<text>.+))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let id = ($parsed.0 | get id)
    let raw = ($parsed.0 | get -o text)
    if $raw == null { return $id }
    let written = ($raw | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    let text = (if $quoted { $written | str substring 1..<(($written | str length) - 1) } else { $written })
    if $text == "" { return null }
    $"($id)[($text)]"
}

# The statements a usecase block reads, translated into the flowchart statements
# the engine draws. A `systemBoundary` opens a scope `end` closes, and a boundary
# the block leaves open throws, naming the header the block wrote and its line —
# the tree reader would otherwise name the `subgraph` this translation made of it.
export def usecase_of [entries: list] {
    mut out = []
    mut open = []
    for entry in $entries {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        let boundary = (usecase_boundary_of $statement)
        if $boundary != null {
            $open = ($open | append $entry)
            $out = ($out | append {line: $line, statement: ($boundary | get statement)})
            continue
        }
        if $statement == "end" and not ($open | is-empty) {
            $open = ($open | take (($open | length) - 1))
            $out = ($out | append $entry)
            continue
        }
        let actor = (usecase_actor_of $statement)
        if $actor != null {
            $out = ($out | append {line: $line, statement: $actor})
            continue
        }
        $out = ($out | append $entry)
    }
    if not ($open | is-empty) {
        let opener = ($open | last)
        error make {
            msg: $"  line ($opener | get line): ($opener | get statement)\n  why: systemBoundary never closed"
        }
    }
    $out
}
