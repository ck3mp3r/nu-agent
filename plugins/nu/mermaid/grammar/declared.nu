use edges.nu *
use state.nu *

# The statement split at the first colon that trails a chain of endpoints: the
# edge text before it, and the transition label after it, trimmed. `null` answers
# a statement with no such colon, and also one whose edge text names a chain of
# more than one transition or carries a flowchart label form: neither has a single
# transition to hang the text on, so the statement stays unaccepted.
export def flow_label_split [state: bool, scope: string, statement: string] {
    if not ($statement | str contains ":") { return null }
    let texts = ($statement | split row ":")
    let last = (($texts | length) - 1)
    for index in 0..<$last {
        let edges = (($texts | take ($index + 1)) | str join ":" | str trim)
        let label = (($texts | skip ($index + 1)) | str join ":" | str trim)
        let marked = (flow_mark_state $state $scope $edges)
        if ($marked == null) { continue }
        let pairs = (flow_chain_of $marked)
        if ($pairs == null) { continue }
        if ($pairs | length) != 1 { return null }
        return {edges: $edges, label: $label}
    }
    null
}

# The node a state statement declares in words: the bar a `state <id> <<fork>>` or
# `state <id> <<join>>` annotation names, the alias `state <id> as <alias>` or
# `state "<text>" as <id>` gives a state, or the description a `<id> : <text>` line
# trails. The text is the label the card shows in place of the id, and the bar is the
# run it draws instead of a box. `null` answers a statement that declares no node —
# the transition forms among them, which keep their own readers: a colon after a
# transition pair is that transition's label, and any other stereotype is
# unaccepted syntax.
export def flow_declared_of [statement: string] {
    let bar = (flow_bar_of $statement)
    if $bar != null { return {id: ($bar | get id), label: "", bar: ($bar | get bar)} }
    let alias = (
        $statement
        | parse --regex '^state\s+(?<id>[A-Za-z0-9_.\-]+)\s+as\s+(?<text>[^<>"{}\[]+)$'
        | to json --raw
        | from json
    )
    if (not ($alias | is-empty)) {
        let text = ($alias.0 | get text | str trim)
        if $text != "" { return {id: ($alias.0 | get id), label: $text, bar: ""} }
    }
    let quoted = (
        $statement
        | parse --regex '^state\s+"(?<text>[^"]+)"\s+as\s+(?<id>[A-Za-z0-9_.\-]+)$'
        | to json --raw
        | from json
    )
    if (not ($quoted | is-empty)) {
        let text = ($quoted.0 | get text | str trim)
        if $text != "" { return {id: ($quoted.0 | get id), label: $text, bar: ""} }
    }
    if ($statement =~ '-{2,}') { return null }
    let described = (
        $statement
        | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)\s*:\s*(?<text>.+)$'
        | to json --raw
        | from json
    )
    if ($described | is-empty) { return null }
    let text = ($described.0 | get text | str trim)
    if $text == "" { return null }
    {id: ($described.0 | get id), label: $text, bar: ""}
}
