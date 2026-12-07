# The two glyphs a state diagram's `[*]` names: the initial pseudo-state and the
# final one. Any other `[*]` outside a state diagram is unaccepted syntax.
export const STATE_START = "●"
export const STATE_FINAL = "◉"

# The `[*]` marker a node id names, or `""` for an id that names none. A marker
# inside a composite carries that composite's id as its prefix, so an inner start
# is never the start its enclosing scope declared.
export def flow_pseudo_kind [name: string] {
    if $name == "__start" or ($name | str ends-with ".__start") {
        "__start"
    } else if $name == "__final" or ($name | str ends-with ".__final") {
        "__final"
    } else {
        ""
    }
}

# The id `scope` gives a `[*]` marker: the root scope names it plainly, and a
# composite prefixes it with its own id.
def flow_pseudo_id [scope: string, which: string] {
    if $scope == "" { $which } else { $"($scope).($which)" }
}

# The statement with its `[*]` pseudo-states named in `scope`, or `null` when it
# carries one a state diagram is the only dialect that may.
export def flow_mark_state [state: bool, scope: string, statement: string] {
    if $state {
        let start = (flow_pseudo_id $scope "__start")
        let final = (flow_pseudo_id $scope "__final")
        if $statement == "[*]" {
            $start
        } else if ($statement | str starts-with "[*]") {
            $statement | str replace --all "[*]" $start
        } else if ($statement | str ends-with "[*]") {
            $statement | str replace --all "[*]" $final
        } else if ($statement | str contains "[*]") {
            null
        } else {
            $statement
        }
    } else if ($statement | str contains "[*]") {
        null
    } else {
        $statement
    }
}

# The one-row bar a state annotation declares: `state <id> <<fork>>` and
# `state <id> <<join>>` name a node their transitions enter and leave, which the
# card draws as a double-line run instead of a box. `null` answers a statement that
# declares no bar; every other stereotype stays unaccepted syntax.
export def flow_bar_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^state\s+(?<id>[A-Za-z0-9_.\-]+)\s*<<(?<kind>fork|join)>>$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {id: ($parsed.0 | get id), bar: ($parsed.0 | get kind)}
}

# The state annotation a single-line `note` names: the state it is attached to and
# the text it shows. `note left of <id> : <text>` and `note right of <id> : <text>`
# read alike, because the card draws the note under its state either way and has no
# left or right margin vocabulary yet. `null` answers every other form — the
# multi-line `note ... end note` block, a floating `note "text"`, a direction word
# the dialect does not name — so such a statement stays unaccepted syntax.
export def flow_note_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^note\s+(?<side>left|right)\s+of\s+(?<state>[A-Za-z0-9_.\-]+)\s*:\s*(?<text>.+)$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let text = ($parsed.0 | get text | str trim)
    if $text == "" { return null }
    {state: ($parsed.0 | get state), text: $text}
}

# A composite state's opening token: the id `state <id> {` declares, or `null` for
# a statement that opens no composite scope.
export def flow_composite_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^state\s+(?<id>[A-Za-z0-9_.\-]+)\s*\{$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {id: ($parsed.0 | get id)}
}

# Whether a statement is the close token of a composite scope.
export def flow_composite_end [statement: string] {
    $statement == "}"
}
