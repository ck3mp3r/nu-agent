# The endpoint grammar: the text one endpoint names and the label it carries, a
# `&` list of endpoints, and the pairs a list statement declares. The statement
# grammar re-exports it, so a block reader reaches every endpoint form through
# the one path.

# One end of an edge: its id, the label its bracket names, and the shape that
# bracket draws. The shape is the bracket's own — `square`, `round`, `curly`,
# `stadium`, `subroutine`, `cylinder`, `hexagon`, `parallelogram-l`,
# `parallelogram-r`, `trapezoid-l`, `trapezoid-r` or `asym` — and a bare id carries
# none, so it draws the square box the family has always drawn. `null` answers text
# that is not an endpoint.
export def flow_endpoint_of [text: string] {
    let parsed = (
        $text
        | parse --regex '^(?<id>[A-Za-z0-9_.\-]+)(?:\{\{(?<hexagon>[^}]*)\}\}|\[\[(?<subroutine>[^\]]*)\]\]|\[\((?<cylinder>[^)]*)\)\]|\(\[(?<stadium>[^\]]*)\]\)|\[/(?<parallelogram_r>[^\]]*)/\]|\[\\(?<parallelogram_l>[^\]]*)\\\]|\[/(?<trapezoid_l>[^\]]*)\\\]|\[\\(?<trapezoid_r>[^\]]*)/\]|>(?<asym>[^\]]*)\]|\[(?<square>[^\]]*)\]|\((?<round>[^)]*)\)|\{(?<braced>[^}]*)\})?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    # The alternates run longest-first, so a nested bracket reads as the shape it
    # wraps: a `[[..]]` before a `[..]`, a `[(..)]` before a `[..]`, a `([..])`
    # before a `(..)`, and a slanted `[` form before the plain square bracket it
    # starts with. The group that took part names both the label and the shape.
    let held = (
        [
            {shape: "hexagon", text: ($parsed.0 | get -o hexagon)}
            {shape: "subroutine", text: ($parsed.0 | get -o subroutine)}
            {shape: "cylinder", text: ($parsed.0 | get -o cylinder)}
            {shape: "stadium", text: ($parsed.0 | get -o stadium)}
            {shape: "parallelogram-r", text: ($parsed.0 | get -o parallelogram_r)}
            {shape: "parallelogram-l", text: ($parsed.0 | get -o parallelogram_l)}
            {shape: "trapezoid-l", text: ($parsed.0 | get -o trapezoid_l)}
            {shape: "trapezoid-r", text: ($parsed.0 | get -o trapezoid_r)}
            {shape: "asym", text: ($parsed.0 | get -o asym)}
            {shape: "square", text: ($parsed.0 | get -o square)}
            {shape: "round", text: ($parsed.0 | get -o round)}
            {shape: "curly", text: ($parsed.0 | get -o braced)}
        ]
        | where { |one| ($one | get text) != null }
    )
    let id = ($parsed.0 | get id)
    if ($held | is-empty) { return {id: $id, label: "", shape: ""} }
    {id: $id, label: ($held | first | get text), shape: ($held | first | get shape)}
}

# The nodes a bare statement declares: an endpoint, or — in a flowchart — every
# member of a `&` list, each read as its own node. `null` answers a statement that
# declares no node, and the list form, which a state diagram does not have.
export def flow_nodes_of [state: bool, statement: string] {
    let texts = (if $state { [$statement] } else { flow_groups_of $statement })
    mut nodes = []
    for text in $texts {
        let node = (flow_endpoint_of $text)
        if $node == null { return null }
        $nodes = ($nodes | append $node)
    }
    $nodes
}

# One edge, as the pair record the caller reads: its two ends, the text between
# them, the label and the shape each endpoint names, whether its separator is
# dotted, whether it is thick, and the glyph each end draws — `none` where a side
# names no end, and the plain `arrow` on the target side of a form that names no
# glyph.
export def flow_pair_of [a: string, b: string, label: string, dashed: bool, from_end: string = "none", to_end: string = "arrow", thick: bool = false] {
    let from = (flow_endpoint_of $a)
    let to = (flow_endpoint_of $b)
    if ($from == null) or ($to == null) { return null }
    [[from to label from_label to_label from_shape to_shape dashed thick from_end to_end]; [
        $from.id $to.id $label $from.label $to.label $from.shape $to.shape $dashed $thick $from_end $to_end
    ]]
}

# The pairs a `&`-list statement declares: every endpoint on one side of its
# separator joined to every endpoint on the other, each pair keeping the label the
# separator writes. A dotted separator is the flowchart's own here too, and each
# pair carries it. `null` answers a statement with no list, and the list forms
# this expansion cannot express — a chain of more than one separator among them,
# which keeps its unaccepted answer rather than drawing a guess.
export def flow_list_pairs_of [statement: string] {
    if (flow_groups_of $statement | length) < 2 { return null }
    let endpoint = '[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?'
    let side = ($endpoint + '(?:\s*&\s*' + $endpoint + ')*')
    let head = '^(?<a>' + $side + ')'
    let tail = '\s*(?<b>' + $side + ')$'
    let forms = [
        {pattern: ($head + '\s*-{2,}>\s*\|(?<label>[^|]*)\|' + $tail), dashed: false}
        {pattern: ($head + '\s*--\s+(?<label>[^-|]+?)\s*-{2,}>' + $tail), dashed: false}
        {pattern: ($head + '\s*-\.\s+(?<label>[^.|-]+?)\s*\.->' + $tail), dashed: true}
        {pattern: ($head + '\s*-\.->\s*\|(?<label>[^|]*)\|' + $tail), dashed: true}
        {pattern: ($head + '\s*-\.->' + $tail), dashed: true}
        {pattern: ($head + '\s*-{2,}>?' + $tail), dashed: false}
    ]
    for form in $forms {
        let parsed = (
            $statement
            | parse --regex ($form | get pattern)
            | to json --raw
            | from json
        )
        if ($parsed | is-empty) { continue }
        let label = ($parsed.0 | get -o label | default "")
        let dashed = ($form | get dashed)
        mut pairs = []
        for from in (flow_groups_of ($parsed.0 | get a)) {
            for to in (flow_groups_of ($parsed.0 | get b)) {
                let pair = (flow_pair_of $from $to $label $dashed)
                if $pair == null { return null }
                $pairs = ($pairs | append ($pair | get 0))
            }
        }
        return $pairs
    }
    null
}

# A statement's `&` groups: the text split on every `&` that stands outside a
# bracket, paren or brace, each group trimmed. An `&` inside a label is that
# label's own text, so it never splits. A text with no list answers one group,
# which is the text itself, so a reader folds its groups through the plain path.
def flow_groups_of [text: string] {
    mut groups = []
    mut group = ""
    mut depth = 0
    for char in ($text | split chars) {
        if $char in ["[" "(" "{"] {
            $depth = $depth + 1
            $group = ($group + $char)
        } else if $char in ["]" ")" "}"] {
            $depth = (if $depth > 0 { $depth - 1 } else { 0 })
            $group = ($group + $char)
        } else if $char == "&" and $depth == 0 {
            $groups = ($groups | append ($group | str trim))
            $group = ""
        } else {
            $group = ($group + $char)
        }
    }
    $groups | append ($group | str trim)
}
