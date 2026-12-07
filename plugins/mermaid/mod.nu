# A mermaid plugin: `render_mermaid` renders the diagram source into a
# character-cell card, and `render_mermaid_preview` draws that card for the
# terminal before the host asks permission. The call writes nothing.

use core.nu *
use ladder.nu *
use parse.nu *
use pie.nu *
use sequence *

def plugin_manifest [] {
    {
        name: "mermaid"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "render_mermaid"
                description: "Render the mermaid diagram source into a character-cell card the terminal draws; the call writes nothing. Flowchart: `graph` or `flowchart` with direction TB (or TD), BT, LR, RL; node text square `a[text]`, round `a(text)` or curly `a{text}`, stadium `a([text])`, subroutine `a[[text]]` or cylinder `a[(text)]`, hexagon `a{{text}}`, parallelogram `a[/text/]` or `a[\\text\\]`, trapezoid `a[/text\\]` or `a[\\text/]`, asymmetric `a>text]`; edges `A --> B`, `A --- B`, `A -.-> B`, chains `A --> B --> C`, node lists `A & B --> C & D` (every listed node joins every other), labelled `A -->|text| B`, `A -- text --> B`, `A -. text .-> B`, `A -.->|text| B`; arrowheads at both ends `A <--> B`; circle or cross end glyphs `A o--o B`, `A x--x B`, `A o-->o B`, `A x-->x B`, `A o-->x B`, `A --o B`, `A --x B`; each of them also with pipe labels: `A <-->|text| B`, `A o--o|text| B`, `A x--x|text| B`, `A o-->o|text| B`, `A x-->x|text| B`, `A o-->x|text| B`, `A --o|text| B`, `A --x|text| B`; dotted end glyphs `A <-.-> B`, `A o-.o B`, `A x-.x B`, `A o-.-> B`, `A x-.-> B`, with pipe labels `A <-.->|text| B`, `A o-.o|text| B`, `A x-.x|text| B`, `A o-.->|text| B`, `A x-.->|text| B`; thick links `A ==> B` and `A === B`, labelled thick `A == text ==> B` and `A ==>|text| B`; `subgraph id [title]` closed by `end`, nested to any depth, `direction` inside honored; `style` and `classDef` lines accepted and ignored; `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text). State: `stateDiagram-v2` top to bottom, `[*]` as the start and final pseudo-states, transitions `A --> B` and `A --> B: label`, aliases `state <id> as <alias>`, quoted-first aliases `state \"<text>\" as <id>` (the quoted text shows in place of the id), and description lines `<id>: <text>` (the alias or description shows in place of the id), composite `state id { ... }`, fork and join annotations `state <id> <<fork>>` and `state <id> <<join>>` drawn as a one-row bar, notes `note left of <id>: <text>` and `note right of <id>: <text>` drawn as a note row under their state's box. Sequence: `sequenceDiagram` or `sequence`, `participant x` and `participant x as alias`, `actor x` and `actor x as alias`, messages `A->B: text`, `A-->B: text`, `A->>B: text`, `A-->>B: text`, `autonumber`, notes `note over A, B: text`, `note left of A: text` and `note right of A: text`; frames `alt` with `else` branches, `opt`, `loop`, `par` with `and` branches, `break`, and `rect` (its colour argument ignored), nested to any depth, closed by `end`; activation suffixes `A->>+B: text` (activates the target) and `A->>-B: text` (deactivates the sender), standalone activation statements `activate <id>` (opens the bar) and `deactivate <id>` (closes it), participant lifecycle `create <id>` and `destroy <id>`, the keyword forms `create participant <id>`, `create actor <id>` (the actor keyword draws the face), `destroy participant <id>` and `destroy actor <id>`; a created lane needs no message (`create <id>` renders the lane and its box); `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text); an activation whose matching deactivation never lands rejects the block. Pie: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` rejects. Any other source, or any unsupported line inside an accepted family, fails the call with a three-line error: `cannot render: <first statement>`, then `line <N>: <statement>` and `why: <reason>`."
                preview: "render_mermaid_preview"
                redraw: true
                parameters: {
                    type: "object"
                    properties: {
                        content: {
                            type: "string"
                            description: "The mermaid diagram source."
                        }
                    }
                    required: ["content"]
                }
            }
        ]
    }
}

# The card for `content` at `width`. The first statement's first token names the
# family; the flowchart, sequence and pie families are drawn, and every dialect
# still waiting for its renderer falls back to the source.
export def render [content: string, width: int] {
    let width = (normalize_width $width)
    let statements = (family_statements $content)
    let family = (
        if ($statements | is-empty) {
            ""
        } else {
            $statements | first | get statement | split row " " | first
        }
    )
    match $family {
        "graph" => (render_flowchart $content $width)
        "flowchart" => (render_flowchart $content $width)
        "stateDiagram-v2" => (render_flowchart $content $width)
        "sequenceDiagram" => (render_sequence $content $width)
        "sequence" => (render_sequence $content $width)
        "pie" => (render_pie $content $width)
        _ => (fallback_card $content $width)
    }
}

# The statements a block's family is read from: one per line, each line split on
# `;`, trimmed, the empty ones and the `%%` comment lines dropped. Each statement
# carries the 1-based physical source line it was written on, so a header reject
# names the line the header sits on and not the top of the block.
def family_statements [content: string] {
    $content
    | lines
    | enumerate
    | each { |row| {line: ($row.index + 1), statement: ($row.item | str trim)} }
    | where { |entry|
        let statement = ($entry | get statement)
        $statement != "" and not ($statement | str starts-with "%%")
    }
    | each { |entry|
        ($entry | get statement)
        | split row ";"
        | each { |statement| {line: ($entry | get line), statement: ($statement | str trim)} }
    }
    | flatten
    | where { |entry| ($entry | get statement) != "" }
}

# The pre-gate card: the render at the terminal's width.
export def render_mermaid_preview [content: string] {
    render $content (read_width)
}

# The declared tool: the source is the whole argument. The family's parse throws
# with the offending statement's line and the reason; this boundary catches that
# throw and fails the call with the block's first statement above them, so the
# model reads the rejection; a drawable block answers the fixed record. The call
# has no side effect; the card is the preview's contract.
export def render_mermaid [content: string] {
    let statements = (family_statements $content)
    let header = (if ($statements | is-empty) { "" } else { $statements | first | get statement })
    try {
        if ($statements | is-empty) {
            error make { msg: "  line 1\n  why: empty source" }
        }
        let header_line = ($statements | first | get line)
        let family = ($statements | first | get statement | split row " " | first)
        match $family {
            "graph" => (parse_flowchart $content)
            "flowchart" => (parse_flowchart $content)
            "stateDiagram-v2" => (parse_flowchart $content)
            "sequenceDiagram" => (parse_sequence $content)
            "sequence" => (parse_sequence $content)
            "pie" => (parse_pie $content)
            _ => (error make { msg: $"  line ($header_line): ($header)\n  why: unknown family" })
        }
    } catch { |e|
        error make { msg: $"cannot render: ($header)\n($e.msg?)" }
    }
    { result: "rendered" }
}
