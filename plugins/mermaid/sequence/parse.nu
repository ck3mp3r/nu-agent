use ../parse.nu *

# ─── Parse ───────────────────────────────────────────────────────────────────

# One participant declaration: the id it names, the label it shows, and whether the
# block wrote it as an `actor` (whose box carries the one-cell `☺` face). `null`
# answers a statement that declares no participant.
#
# A name a block may write for a participant or a message end starts with a
# letter, a digit or `_` and never ends with `-`.
def seq_participant_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<keyword>participant|actor)\s+(?<id>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?:\s+as\s+(?<alias>.+))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let id = ($parsed.0 | get id)
    let alias = ($parsed.0 | get -o alias | default "" | str trim)
    {
        id: $id
        label: (if $alias == "" { $id } else { $alias })
        actor: (($parsed.0 | get keyword) == "actor")
    }
}

# One message: its two ends, the arrow the block wrote, its text, and the activation
# suffix that rides the arrow — `+` opens a bar on the target, `-` closes the one the
# sender opened. `null` answers a statement that names no message.
def seq_message_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<from>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?<arrow>-->>|-->|->>|->)(?<active>[+-])?(?<to>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?::\s*(?<text>.*))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let arrow = ($parsed.0 | get arrow)
    let active = ($parsed.0 | get -o active | default "")
    {
        from: ($parsed.0 | get from)
        to: ($parsed.0 | get to)
        text: ($parsed.0 | get -o text | default "" | str trim)
        dashed: ($arrow | str starts-with "--")
        filled: ($arrow | str ends-with ">>")
        to_active: ($active == "+")
        from_deactivate: ($active == "-")
    }
}

# One participant lifecycle statement: `create <id>` marks a participant whose box
# draws at the first row that names it (or on the `create` row itself when no row
# names it), `destroy <id>` ends its lifeline there, `activate <id>` opens an
# activation bar on its own row, and `deactivate <id>` closes the bar that row holds
# open. `create` and `destroy` also take the `participant` or `actor` keyword mermaid
# writes after them, which only `create` reads: it makes the box an actor's. The
# words are matched longest-first. `null` answers a statement that declares or ends
# no participant, and the keyword on a statement that takes none.
def seq_life_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<word>activate|deactivate|create|destroy)\s+(?:(?<kw>participant|actor)\s+)?(?<id>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let word = ($parsed.0 | get word)
    let kw = ($parsed.0 | get -o kw | default "")
    if $kw != "" and not ($word in ["create" "destroy"]) { return null }
    {kind: $word, id: ($parsed.0 | get id), kw: $kw}
}

# One note: the form the block wrote, the lanes it names, and its text. `null`
# answers a statement that names no note, so a form outside the accepted set — a
# note with no direction word, one with no `: text` clause — falls to the message
# reader and rejects the block.
def seq_note_of [statement: string] {
    let over = (
        $statement
        | parse --regex '^note\s+over\s+(?<a>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)(?:\s*,\s*(?<b>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?))?\s*:\s*(?<text>.*)$'
        | to json --raw
        | from json
    )
    if (not ($over | is-empty)) {
        let other = ($over.0 | get -o b | default "" | str trim)
        let first = ($over.0 | get a)
        let lanes = (if $other == "" { [$first] } else { [$first $other] })
        return {kind: "over", lanes: $lanes, text: ($over.0 | get text | str trim)}
    }
    let side = (
        $statement
        | parse --regex '^note\s+(?<side>left|right)\s+of\s+(?<a>[A-Za-z0-9_](?:[A-Za-z0-9_.\-]*[A-Za-z0-9_.])?)\s*:\s*(?<text>.*)$'
        | to json --raw
        | from json
    )
    if ($side | is-empty) { return null }
    {
        kind: ($side.0 | get side)
        lanes: [($side.0 | get a)]
        text: ($side.0 | get text | str trim)
    }
}

# One frame header: the form the block opened and the text it wrote. `rect`'s
# argument names a colour, and this renderer has no colour channel, so a `rgb` or
# `rgba` call is read and dropped: its wall draws blank. `null` answers a statement
# that opens no frame.
def seq_frame_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<form>alt|opt|loop|par|break|rect)(?:\s+(?<text>.*))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    let form = ($parsed.0 | get form)
    let written = ($parsed.0 | get -o text | default "" | str trim)
    let text = (if $form == "rect" and ($written | str starts-with "rgb") { "" } else { $written })
    {form: $form, text: $text}
}

# One branch divider inside a frame: the word the block wrote (`else` for an `alt`
# branch, `and` for a `par` branch) and the text beside it. `null` answers a
# statement that divides no branch.
def seq_divider_of [statement: string] {
    let parsed = (
        $statement
        | parse --regex '^(?<word>else|and)(?:\s+(?<text>.*))?$'
        | to json --raw
        | from json
    )
    if ($parsed | is-empty) { return null }
    {word: ($parsed.0 | get word), text: ($parsed.0 | get -o text | default "" | str trim)}
}

# The label a frame's top wall carries: the form and its text. `rect` writes no
# keyword on its wall, so a `rect` carries its text alone.
def seq_frame_label [form: string, text: string] {
    if $form == "rect" { return $text }
    if $text == "" { return $form }
    $"($form): ($text)"
}

# The label a branch divider carries: the branch word and its text.
def seq_branch_label [word: string, text: string] {
    if $text == "" { return $word }
    $"($word): ($text)"
}

# Every frame open at a member's row claims that member's lanes, so an enclosing
# frame's wall spans its nested frames' members too.
def seq_frame_claim [body: list, open: list, lanes: list] {
    mut out = $body
    for frame in $open {
        let at = ($frame | get at)
        let entry = ($out | get $at)
        let seen = ($entry | get lanes)
        $out = ($out | update $at ($entry | update lanes ($seen | append $lanes | uniq)))
    }
    $out
}

# The diagram a sequence block declares: its participants in first-seen order, its
# messages in source order, and the body a card draws — messages, notes, `create` and
# `destroy` rows in source order, with a frame's open, divider and close markers
# around the rows it holds. A message after an `autonumber` line carries its running
# number in its text. A block this renderer does not accept throws, carrying the
# statement it rejected (or, where the cause is a bar or frame left open, the line
# and statement that opened it) and the reason: an activation no later line closes,
# a deactivation with none open, a frame with no close, a close token with no frame
# open, a divider outside its frame's form, a `create` of a name the block already
# declared, a message that names a destroyed participant, or any other line a
# sequence block may not carry here. The caller then prints the source instead of a
# picture missing the lines it dropped.
export def parse_sequence [content: string] {
    let statements = (statements_of $content)
    if ($statements | is-empty) { error make { msg: "  line 1\n  why: empty source" } }
    let head = ($statements | first | get statement)
    let head_line = ($statements | first | get line)
    if $head != "sequenceDiagram" and $head != "sequence" {
        error make { msg: $"  line ($head_line): ($head)\n  why: unknown family" }
    }
    mut participants = []
    mut messages = []
    mut body = []
    mut open = []
    mut active = []
    mut dead = []
    mut numbering = false
    mut number = 1
    for entry in ($statements | skip 1) {
        let statement = ($entry | get statement)
        let line = ($entry | get line)
        let declared = (seq_participant_of $statement)
        if $declared != null {
            if not ($participants | any { |seen| ($seen | get id) == ($declared | get id) }) {
                $participants = ($participants | append $declared)
            }
            continue
        }
        if $statement == "autonumber" {
            $numbering = true
            continue
        }
        let frame = (seq_frame_of $statement)
        if $frame != null {
            $body = (
                $body
                | append {
                    kind: "frame_top"
                    label: (seq_frame_label ($frame | get form) ($frame | get text))
                    lanes: []
                }
            )
            $open = (
                $open
                | append {
                    form: ($frame | get form)
                    at: (($body | length) - 1)
                    line: $line
                    text: $statement
                }
            )
            continue
        }
        if $statement == "end" {
            if ($open | is-empty) {
                error make { msg: $"  line ($line): ($statement)\n  why: no frame is open here" }
            }
            $open = ($open | take (($open | length) - 1))
            $body = ($body | append {kind: "frame_bottom"})
            continue
        }
        let divider = (seq_divider_of $statement)
        if $divider != null {
            if ($open | is-empty) {
                error make { msg: $"  line ($line): ($statement)\n  why: no frame is open here" }
            }
            let word = ($divider | get word)
            let form = (($open | last) | get form)
            let paired = (
                ($word == "else" and $form == "alt") or ($word == "and" and $form == "par")
            )
            if not $paired {
                error make { msg: $"  line ($line): ($statement)\n  why: no ($form) frame is open here" }
            }
            $body = (
                $body
                | append {kind: "frame_div", label: (seq_branch_label $word ($divider | get text))}
            )
            continue
        }
        let life = (seq_life_of $statement)
        if $life != null {
            let name = ($life | get id)
            let kind = ($life | get kind)
            let known = ($participants | any { |seen| ($seen | get id) == $name })
            if $kind == "create" {
                if $known {
                    error make { msg: $"  line ($line): ($statement)\n  why: participant already declared" }
                }
                if $name in $dead {
                    error make { msg: $"  line ($line): ($statement)\n  why: participant already destroyed" }
                }
                let actor = (($life | get kw) == "actor")
                $participants = (
                    $participants | append {id: $name, label: $name, actor: $actor, created: true}
                )
                $body = ($body | append {kind: "create", id: $name})
                continue
            }
            if $name in $dead {
                error make { msg: $"  line ($line): ($statement)\n  why: participant already destroyed" }
            }
            if $kind == "activate" {
                if ($active | any { |bar| ($bar | get id) == $name }) {
                    error make { msg: $"  line ($line): ($statement)\n  why: activation already open" }
                }
                $active = ($active | append {id: $name, line: $line, text: $statement})
            }
            if $kind == "deactivate" {
                if not ($active | any { |bar| ($bar | get id) == $name }) {
                    error make { msg: $"  line ($line): ($statement)\n  why: no activation to close" }
                }
                $active = ($active | where { |bar| ($bar | get id) != $name })
            }
            if not $known { $participants = ($participants | append {id: $name, label: $name, actor: false}) }
            if $kind == "destroy" { $dead = ($dead | append $name) }
            $body = ($body | append {kind: $kind, id: $name})
            continue
        }
        let note = (seq_note_of $statement)
        if $note != null {
            for name in ($note | get lanes) {
                if not ($participants | any { |seen| ($seen | get id) == $name }) {
                    $participants = ($participants | append {id: $name, label: $name, actor: false})
                }
            }
            $body = ($body | append {kind: "note", note: $note})
            $body = (seq_frame_claim $body $open ($note | get lanes))
            continue
        }
        let message = (seq_message_of $statement)
        if $message == null {
            error make { msg: $"  line ($line): ($statement)\n  why: not a recognizable sequence statement" }
        }
        for name in [($message | get from) ($message | get to)] {
            if $name in $dead {
                error make { msg: $"  line ($line): ($statement)\n  why: participant already destroyed" }
            }
        }
        if ($message | get to_active) {
            let target = ($message | get to)
            if ($active | any { |bar| ($bar | get id) == $target }) {
                error make { msg: $"  line ($line): ($statement)\n  why: activation already open" }
            }
            $active = ($active | append {id: $target, line: $line, text: $statement})
        }
        if ($message | get from_deactivate) {
            let sender = ($message | get from)
            if not ($active | any { |bar| ($bar | get id) == $sender }) {
                error make { msg: $"  line ($line): ($statement)\n  why: no activation to close" }
            }
            $active = ($active | where { |bar| ($bar | get id) != $sender })
        }
        for name in [($message | get from) ($message | get to)] {
            if not ($participants | any { |seen| ($seen | get id) == $name }) {
                $participants = ($participants | append {id: $name, label: $name, actor: false})
            }
        }
        let text = ($message | get text)
        let written = (
            $message
            | merge { text: (if $numbering { $"($number). ($text)" } else { $text }) }
        )
        $messages = ($messages | append $written)
        $body = ($body | append {kind: "message", message: $written})
        $body = (seq_frame_claim $body $open [($written | get from) ($written | get to)])
        if $numbering { $number = $number + 1 }
    }
    if not ($open | is-empty) {
        let frame = ($open | last)
        error make {
            msg: $"  line (($frame | get line)): ($frame | get text)\n  why: ($frame | get form) frame never closed"
        }
    }
    if not ($active | is-empty) {
        let bar = ($active | first)
        error make {
            msg: $"  line (($bar | get line)): ($bar | get text)\n  why: activation never closed"
        }
    }
    if ($participants | is-empty) {
        error make { msg: $"  line ($head_line): ($head)\n  why: no participants declared" }
    }
    # A created participant's box stands on the row of the message that first names
    # it. A created participant no message names still draws: its box stands on the
    # `create` row itself. So this tail only records which created lanes a message
    # anchors, and stamps that answer on each `create` body entry for the planner.
    mut anchors = []
    for participant in ($participants | where { |seen| ($seen | get -o created | default false) }) {
        let id = ($participant | get id)
        let anchored = (
            $messages | any { |message| ($message | get from) == $id or ($message | get to) == $id }
        )
        $anchors = ($anchors | append {id: $id, anchored: $anchored})
    }
    for entry in ($body | enumerate) {
        let item = ($entry | get item)
        if ($item | get kind) != "create" { continue }
        let id = ($item | get id)
        let anchored = ($anchors | where { |seen| ($seen | get id) == $id } | get anchored | first)
        $body = ($body | update ($entry | get index) ($item | merge {anchored: $anchored}))
    }
    {participants: $participants, messages: $messages, body: $body}
}