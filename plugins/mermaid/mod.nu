# A mermaid plugin: `render_mermaid` renders the diagram source into a
# character-cell card, and `render_mermaid_preview` draws that card for the
# terminal before the host asks permission. The call writes nothing.

use core.nu *
use ladder.nu *
use parse.nu *
use pie.nu *
use sequence.nu *

def plugin_manifest [] {
    {
        name: "mermaid"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "render_mermaid"
                description: "Render the mermaid diagram source into a character-cell card. Flowchart family: `graph` or `flowchart` with direction LR, RL, TB or BT (`TD` reads as TB; no direction is top to bottom), with `subgraph` containers closed by `end` — bare or `[<title>]`-titled, nested to any depth, `direction` keywords inside honored — and edges among members, outside nodes and container ids. State family: `stateDiagram-v2`, top to bottom, `[*]` drawn as the start and final pseudo-states, with labeled transitions, including composite states. Sequence family: `sequenceDiagram` or `sequence` with participants and `A->B: text` messages over `->`, `-->`, `->>`, `-->>`; activation suffixes, notes, and alt or loop frames reject the block. Pie family: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` is not accepted. Any other source, or any unsupported line inside an accepted family, fails the call with `cannot render:` and the block's first statement."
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
    let statements = (family_statements $content)
    let family = (
        if ($statements | is-empty) {
            ""
        } else {
            $statements | first | split row " " | first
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
# `;`, trimmed, the empty ones and the `%%` comment lines dropped.
def family_statements [content: string] {
    $content
    | lines
    | each { |line| $line | str trim }
    | where { |line| $line != "" and not ($line | str starts-with "%%") }
    | each { |line| $line | split row ";" }
    | flatten
    | each { |statement| $statement | str trim }
    | where { |statement| $statement != "" }
}

# Whether the dispatcher above has no picture for `content`: a block whose first
# statement names no accepted family, or a block its family's parse rejects. The
# parses are the renderers' own conditions, so this answers exactly when `render`
# draws the verbatim source.
def undrawable [content: string] {
    let statements = (family_statements $content)
    if ($statements | is-empty) { return true }
    let family = ($statements | first | split row " " | first)
    let parsed = (
        match $family {
            "graph" => (parse_flowchart $content)
            "flowchart" => (parse_flowchart $content)
            "stateDiagram-v2" => (parse_flowchart $content)
            "sequenceDiagram" => (parse_sequence $content)
            "sequence" => (parse_sequence $content)
            "pie" => (parse_pie $content)
            _ => null
        }
    )
    ($parsed | to json --raw | from json) == null
}

# The pre-gate card: the render at the terminal's width.
export def render_mermaid_preview [content: string] {
    render $content (read_width)
}

# The declared tool: the source is the whole argument. A block the dispatcher
# cannot draw fails the call with its first statement, so the model reads the
# rejection; a drawable block answers the fixed record. The call has no side
# effect; the card is the preview's contract.
export def render_mermaid [content: string] {
    if (undrawable $content) {
        let statements = (family_statements $content)
        let header = (if ($statements | is-empty) { "" } else { $statements | first })
        error make { msg: $"cannot render: ($header)" }
    }
    { result: "rendered" }
}
