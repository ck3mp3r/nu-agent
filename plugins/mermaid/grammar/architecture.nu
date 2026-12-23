# The architecture family's statement translation: mermaid declares group
# membership with `in <group>` rather than by where a line sits, so this translator
# reads every declaration first and then emits the flowchart statements the
# engine already draws — each `group` a `subgraph` block wrapping its members,
# each `service` and `junction` a node, each edge the flowchart edge its arrowheads
# name. Icons drop, the side letters drop, and every rewritten statement keeps the
# source line it was written on.

# A label as the card shows it: trimmed, and the quotes a quoted label wraps
# stripped, which is the rule a container title reads by.
def architecture_label [text: string] {
    let written = ($text | str trim)
    let quoted = (
        ($written | str length) > 1
        and ($written | str starts-with '"')
        and ($written | str ends-with '"')
    )
    if $quoted { $written | str substring 1..<(($written | str length) - 1) } else { $written }
}

# The container a `group` declaration opens: its id, the label its bracket names,
# the group it sits in, and the statement as written. `null` answers a statement
# that declares no group, a malformed one included.
def architecture_group_of [statement: string, line: int] {
    let parsed = (
        $statement
        | parse --regex '^group\s+(?<id>[A-Za-z0-9_.\-]+)(?:\(\([^)]*\)\)|\([^)]*\))?(?:\[(?<label>[^\]]*)\])?(?:\s+in\s+(?<parent>[A-Za-z0-9_.\-]+))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {
        id: ($parsed.0 | get id)
        label: (architecture_label ($parsed.0 | get -o label | default ""))
        parent: ($parsed.0 | get -o parent | default "")
        line: $line
        raw: $statement
    }
}

# The node a `service` or `junction` declaration names: the id, the statement that
# draws it — the labelled square box a service carries, the bare box of a
# junction — the group its `in` puts it in, and the statement as written.
# `null` answers a statement that declares neither.
def architecture_member_of [statement: string, line: int] {
    let service = (
        $statement
        | parse --regex '^service\s+(?<id>[A-Za-z0-9_.\-]+)(?:\(\([^)]*\)\)|\([^)]*\))?(?:\[(?<label>[^\]]*)\])?(?:\s+in\s+(?<group>[A-Za-z0-9_.\-]+))?$'
        | to json --raw
        | from json
    )
    let junction = (
        if ($service | is-empty) {
            $statement | parse --regex '^junction\s+(?<id>[A-Za-z0-9_.\-]+)(?:\s+in\s+(?<group>[A-Za-z0-9_.\-]+))?$' | to json --raw | from json
        } else {
            []
        }
    )
    if ($service | is-empty) and ($junction | is-empty) { return null }
    if ($junction | is-empty) {
        let id = ($service.0 | get id)
        let label = (architecture_label ($service.0 | get -o label | default ""))
        let node = (if $label == "" { $id } else { $"($id)[($label)]" })
        return {
            id: $id
            node: $node
            group: ($service.0 | get -o group | default "")
            line: $line
            raw: $statement
        }
    }
    {
        id: ($junction.0 | get id)
        node: ($junction.0 | get id)
        group: ($junction.0 | get -o group | default "")
        line: $line
        raw: $statement
    }
}

# The flowchart edge an architecture edge names: the two ids and the arrowheads
# the statement carries between its side letters. A bare `--` draws the flow's
# `---`, each arrow its own headed form, and a label mid-arrow the flowchart's
# `-- text -->` form. `null` answers an arrow pair this renderer does not draw.
def architecture_edge_text [a: string, b: string, mid: string] {
    if $mid == "--" { return ($a + " --- " + $b) }
    if $mid == "-->" { return ($a + " --> " + $b) }
    if $mid == "<--" { return ($a + " <-- " + $b) }
    if $mid == "<-->" { return ($a + " <--> " + $b) }
    let labelled = (
        $mid
        | parse --regex '^--\s+(?<label>[^-]+?)\s+-->$'
        | to json --raw
        | from json
    )
    if ($labelled | is-empty) { return null }
    let text = (architecture_label ($labelled.0 | get label))
    if $text == "" { return null }
    $a + " -- " + $text + " --> " + $b
}

# The edge a statement declares: its two ids either side of the side letters, the
# separator and its label between them, read into the flowchart edge the engine
# draws. `null` answers a statement that declares no edge.
def architecture_edge_of [statement: string, line: int] {
    let parsed = (
        $statement
        | parse --regex '^(?<a>[A-Za-z0-9_.\-]+):(?<x>[LRTB])\s+(?<mid>.+?)\s+(?<y>[LRTB]):(?<b>[A-Za-z0-9_.\-]+)$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let text = (architecture_edge_text ($parsed.0 | get a) ($parsed.0 | get b) ($parsed.0 | get mid | str trim))
    if $text == null { return null }
    {line: $line, statement: $text}
}

# Every group id that hangs off a root group, at any depth. A group none of them
# reaches sits in a parent cycle and so is never drawn.
def architecture_reachable [groups: list] {
    mut seen = ($groups | where { |one| ($one | get parent) == "" } | each { |one| $one | get id })
    loop {
        let more = (
            $groups
            | where { |one| (($one | get parent) in $seen) and not (($one | get id) in $seen) }
            | each { |one| $one | get id }
        )
        if ($more | is-empty) { break }
        $seen = ($seen | append $more)
    }
    $seen
}

# One group's `subgraph` block: its header, then its own members and its child
# groups in the order the block declared them, then the `end` that closes it.
def architecture_group_block [group: record, groups: list, members: list, inside: list] {
    let id = ($group | get id)
    let here = ($inside | append $id)
    let label = ($group | get label)
    let header = (if $label == "" { "subgraph " + $id } else { "subgraph " + $id + "[" + $label + "]" })
    let own = (
        $members
        | where { |one| ($one | get group) == $id }
        | each { |one| {line: ($one | get line), order: ($one | get line), text: ($one | get node), block: null} }
    )
    let children = (
        $groups
        | where { |one| (($one | get parent) == $id) and not (($one | get id) in $here) }
        | each { |one| {line: ($one | get line), order: ($one | get line), text: "", block: $one} }
    )
    let parts = (($own | append $children) | sort-by order)
    mut out = [{line: ($group | get line), statement: $header}]
    for part in $parts {
        let block = ($part | get -o block)
        if $block != null {
            $out = ($out | append (architecture_group_block $block $groups $members $here))
        } else {
            $out = ($out | append {line: ($part | get line), statement: ($part | get text)})
        }
    }
    $out | append {line: ($group | get line), statement: "end"}
}

# The flowchart statements an architecture block reads: the declarations become
# the container tree their `in` clauses name, root members first, then every root
# group's block, then the edges. A statement the vocabulary does not name throws
# under the family the header declared, a member or group naming a group the block
# never declared throws naming that group, and a group declared twice throws.
export def architecture_of [entries: list, family: string] {
    mut groups = []
    mut members = []
    mut edges = []
    for entry in $entries {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        let group = (architecture_group_of $statement $line)
        if $group != null {
            let id = ($group | get id)
            if ($groups | any { |one| ($one | get id) == $id }) {
                error make { msg: $"  line ($line): ($statement)\n  why: the group ($id) is declared twice" }
            }
            $groups = ($groups | append $group)
            continue
        }
        let member = (architecture_member_of $statement $line)
        if $member != null {
            $members = ($members | append $member)
            continue
        }
        let edge = (architecture_edge_of $statement $line)
        if $edge != null {
            $edges = ($edges | append $edge)
            continue
        }
        error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable ($family) statement" }
    }
    let group_ids = ($groups | each { |one| $one | get id })
    for one in $groups {
        let parent = ($one | get parent)
        if $parent != "" and not ($parent in $group_ids) {
            error make { msg: $"  line ($one | get line): ($one | get raw)\n  why: the group ($parent) is not declared" }
        }
    }
    for one in $members {
        let group = ($one | get group)
        if $group != "" and not ($group in $group_ids) {
            error make { msg: $"  line ($one | get line): ($one | get raw)\n  why: the group ($group) is not declared" }
        }
    }
    let reachable = (architecture_reachable $groups)
    for one in $groups {
        if not (($one | get id) in $reachable) {
            error make { msg: $"  line ($one | get line): ($one | get raw)\n  why: the group ($one | get id) is nested inside itself" }
        }
    }
    mut out = []
    for one in ($members | where { |one| ($one | get group) == "" }) {
        $out = ($out | append {line: ($one | get line), statement: ($one | get node)})
    }
    for one in ($groups | where { |one| ($one | get parent) == "" }) {
        $out = ($out | append (architecture_group_block $one $groups $members []))
    }
    for one in $edges {
        $out = ($out | append $one)
    }
    $out
}
