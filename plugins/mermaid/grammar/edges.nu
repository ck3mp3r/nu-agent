use ../endpoints.nu *

# The edges one statement declares, as its adjacent pairs, plus the labels the
# endpoints name inline. `null` answers a statement that declares no edge.
#
# Three solid arrow forms are accepted — `-->`, `---`, `--` — and a chain splits
# into its adjacent pairs. A labelled edge keeps its text: `A -->|t| B` and
# `A -- t --> B` both answer one pair carrying `t`. A dotted separator is the
# flowchart's own: `A -.-> B`, `A -. t .-> B` and `A -.->|t| B` answer one pair
# carrying `dashed` true, and a state diagram — which has no dotted transition —
# reads the statement with none of them, so it rejects it. A thick separator is the
# flowchart's own too: `A ==> B`, `A === B`, `A == t ==> B` and `A ==>|t| B` answer
# one pair carrying `thick` true, and a state diagram rejects every one of them. The
# bare `={3,}` separator draws no head — its pair carries `to_end` none, as a `---`
# separator does — and the arrowed forms keep the arrow their `>` names.
# A thick statement is never a chain, so it does not reach the chain reader.
#
# A separator may name a glyph at either end in place of the plain head: `o` a
# circle, `x` a cross, and `<` an arrowhead at the source. The pair carries both
# ends as data — `none`, `arrow`, `circle` or `cross` — and the arrow an end form
# writes through its glyph collapses into that glyph, because one cell holds one
# glyph. A glyph names its form on a separator of exactly two dashes: a longer run
# names no form, so its statement rejects rather than drawing the two-dash card. An
# end form takes a pipe label after it — `A o--o|t| B` — the label riding the pair
# as the plain pipe form's does. A dot inside the dash run names the same form
# dotted: `A <-.-> B`, `A o-.o B`, `A x-.x B`, `A o-.-> B` and `A x-.-> B` answer
# one pair carrying `dashed` true, and their pipe tails ride the same group. A
# state diagram has none of these forms either, so it rejects them too.
export def flow_edges_of [statement: string, state: bool = false] {
    let labelled = (
        $statement
        | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*-{2,}>\s*\|(?<label>[^|]*)\|\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
        | to json --raw
        | from json
    )
    if (not ($labelled | is-empty)) {
        let a = ($labelled.0 | get a)
        let b = ($labelled.0 | get b)
        let label = ($labelled.0 | get label)
        return (flow_pair_of $a $b $label false)
    }
    let dashed = (
        $statement
        | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*--\s+(?<label>[^-|]+?)\s*-{2,}>\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
        | to json --raw
        | from json
    )
    if (not ($dashed | is-empty)) {
        let a = ($dashed.0 | get a)
        let b = ($dashed.0 | get b)
        let label = ($dashed.0 | get label)
        return (flow_pair_of $a $b $label false)
    }
    if not $state {
        let thick_pipe = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*={2,}>\s*\|(?<label>[^|]*)\|\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($thick_pipe | is-empty)) {
            let a = ($thick_pipe.0 | get a)
            let b = ($thick_pipe.0 | get b)
            let label = ($thick_pipe.0 | get label)
            return (flow_pair_of $a $b $label false "none" "arrow" true)
        }
        let thick_labelled = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*={2,}\s+(?<label>[^=|]+?)\s*={2,}>\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($thick_labelled | is-empty)) {
            let a = ($thick_labelled.0 | get a)
            let b = ($thick_labelled.0 | get b)
            let label = ($thick_labelled.0 | get label)
            return (flow_pair_of $a $b $label false "none" "arrow" true)
        }
        let thick_arrowed = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*={2,}>\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($thick_arrowed | is-empty)) {
            let a = ($thick_arrowed.0 | get a)
            let b = ($thick_arrowed.0 | get b)
            return (flow_pair_of $a $b "" false "none" "arrow" true)
        }
        let thick = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*={3,}\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($thick | is-empty)) {
            let a = ($thick.0 | get a)
            let b = ($thick.0 | get b)
            return (flow_pair_of $a $b "" false "none" "none" true)
        }
        let dotted_labelled = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*-\.\s+(?<label>[^.|-]+?)\s*\.->\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($dotted_labelled | is-empty)) {
            let a = ($dotted_labelled.0 | get a)
            let b = ($dotted_labelled.0 | get b)
            let label = ($dotted_labelled.0 | get label)
            return (flow_pair_of $a $b $label true)
        }
        let dotted = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*-\.->\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($dotted | is-empty)) {
            let a = ($dotted.0 | get a)
            let b = ($dotted.0 | get b)
            return (flow_pair_of $a $b "" true)
        }
        let piped = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*-\.->\s*\|(?<label>[^|]*)\|\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($piped | is-empty)) {
            let a = ($piped.0 | get a)
            let b = ($piped.0 | get b)
            let label = ($piped.0 | get label)
            return (flow_pair_of $a $b $label true)
        }
        let ended = (
            $statement
            | parse --regex '^(?<a>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)\s*(?<left><|o|x)?(?<dash>-{2}|-\.-?)(?<arrow>>)?(?<right>o|x)?\s*(?:\|(?<label>[^|]*)\|)?\s*(?<b>[A-Za-z0-9_.\-]+(?:\{\{[^}]*\}\}|\[\[[^\]]*\]\]|\[\([^)]*\)\]|\(\[[^\]]*\]\)|\[/[^\]]*/\]|\[\\[^\]]*\\\]|\[/[^\]]*\\\]|\[\\[^\]]*/\]|>[^\]]*\]|\[[^\]]*\]|\([^)]*\)|\{[^}]*\})?)$'
            | to json --raw
            | from json
        )
        if (not ($ended | is-empty)) {
            let left = ($ended.0 | get -o left | default "")
            let dash = ($ended.0 | get -o dash | default "")
            let arrow = ($ended.0 | get -o arrow | default "")
            let right = ($ended.0 | get -o right | default "")
            let label = ($ended.0 | get -o label | default "")
            let ends = (flow_end_pair $left $dash $arrow $right)
            if $ends != null {
                let a = ($ended.0 | get a)
                let b = ($ended.0 | get b)
                return (flow_pair_of $a $b $label ($ends | get dashed) ($ends | get from) ($ends | get to))
            }
        }
        # A statement naming several endpoints on one side of its separator is a
        # `&` list: every endpoint on that side joins every endpoint on the other.
        let listed = (flow_list_pairs_of $statement)
        if $listed != null { return $listed }
    }
    flow_chain_of $statement
}

# The two ends the glyphs either side of a separator name, or `null` for a
# separator this renderer draws as no end form. `left` and `right` are the glyphs
# the separator carries, `dash` the run between them, and `arrow` the `>` it may
# carry: a shape outside the accepted list answers `null`, so the statement falls
# through to the chain reader and stays unaccepted there rather than drawing a form
# nobody named. A row's `dashed` is the run's own: the dot rows carry it true.
def flow_end_pair [left: string, dash: string, arrow: string, right: string] {
    let accepted = (
        [
            {left: "<", dash: "--", arrow: ">", right: "", from: "arrow", to: "arrow", dashed: false}
            {left: "<", dash: "--", arrow: "", right: "", from: "arrow", to: "none", dashed: false}
            {left: "o", dash: "--", arrow: "", right: "o", from: "circle", to: "circle", dashed: false}
            {left: "x", dash: "--", arrow: "", right: "x", from: "cross", to: "cross", dashed: false}
            {left: "", dash: "--", arrow: "", right: "o", from: "none", to: "circle", dashed: false}
            {left: "", dash: "--", arrow: "", right: "x", from: "none", to: "cross", dashed: false}
            {left: "o", dash: "--", arrow: ">", right: "o", from: "circle", to: "circle", dashed: false}
            {left: "x", dash: "--", arrow: ">", right: "x", from: "cross", to: "cross", dashed: false}
            {left: "o", dash: "--", arrow: ">", right: "x", from: "circle", to: "cross", dashed: false}
            {left: "<", dash: "-.-", arrow: ">", right: "", from: "arrow", to: "arrow", dashed: true}
            {left: "", dash: "-.-", arrow: "", right: "", from: "none", to: "none", dashed: true}
            {left: "o", dash: "-.", arrow: "", right: "o", from: "circle", to: "circle", dashed: true}
            {left: "x", dash: "-.", arrow: "", right: "x", from: "cross", to: "cross", dashed: true}
            {left: "o", dash: "-.-", arrow: ">", right: "", from: "circle", to: "arrow", dashed: true}
            {left: "x", dash: "-.-", arrow: ">", right: "", from: "cross", to: "arrow", dashed: true}
        ]
        | to json --raw
        | from json
        | where { |one|
            ($one | get left) == $left and ($one | get dash) == $dash and ($one | get arrow) == $arrow and ($one | get right) == $right
        }
    )
    if ($accepted | is-empty) { return null }
    {from: ($accepted.0 | get from), to: ($accepted.0 | get to), dashed: ($accepted.0 | get dashed)}
}

# The adjacent pairs of a statement read as a plain chain of endpoints: the pairs
# themselves, and the labels their endpoints name inline. `null` answers a
# statement with no arrow, or one whose text is not a chain of endpoints alone.
export def flow_chain_of [statement: string] {
    if ($statement !~ '-{2,}') { return null }
    let texts = (
        $statement
        | str replace --all --regex '\s*-{2,}>?\s*' "\u{1}"
        | split row "\u{1}"
        | each { |text| $text | str trim }
    )
    # The `>` a separator writes names the head its target end draws: a chain whose
    # separator carries none is arrowless there, so `A --- B` reaches the wall with the
    # run's own line.
    let arrowed = (
        $statement
        | parse --regex '\s*-{2,}(?<arrow>>?)\s*'
        | each { |one| ($one | get arrow) != "" }
    )
    mut ends = []
    for text in $texts {
        if $text == "" { return null }
        let end = (flow_endpoint_of $text)
        if ($end == null) { return null }
        $ends = ($ends | append $end)
    }
    mut pairs = []
    let last = (($ends | length) - 1)
    for index in 0..<$last {
        let from = ($ends | get $index)
        let to = ($ends | get ($index + 1))
        $pairs = (
            $pairs
            | append {
                from: $from.id
                to: $to.id
                label: ""
                from_label: $from.label
                to_label: $to.label
                from_shape: $from.shape
                to_shape: $to.shape
                dashed: false
                thick: false
                from_end: "none"
                to_end: (if ($arrowed | get $index) { "arrow" } else { "none" })
            }
        )
    }
    $pairs
}
