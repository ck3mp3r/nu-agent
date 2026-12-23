# A mermaid plugin: `render_mermaid` renders the diagram source into a
# character-cell card, and `render_mermaid_preview` draws that card for the
# terminal before the host asks permission. The call writes nothing.

use core.nu *
use ladder.nu *
use parse.nu *
use pie.nu *
use sequence *
use block *
use class.nu *
use er.nu *
use requirement.nu *
use c4.nu *
use mindmap.nu *
use gitgraph.nu *
use timeline.nu *
use treeview.nu *
use kanban.nu *

def plugin_manifest [] {
    {
        name: "mermaid"
        version: "0.1.0"
        capabilities: []
        tools: [
            {
                name: "render_mermaid"
                description: "Render the mermaid diagram source into a character-cell card the terminal draws; the call writes nothing. A leading YAML frontmatter block — an open `---` line, any body, a closing `---` line — is accepted and ignored; a `---` without its closing `---` is not frontmatter. Flowchart: `graph` or `flowchart` with direction TB (or TD), BT, LR, RL; node text square `a[text]`, round `a(text)` or curly `a{text}`, stadium `a([text])`, subroutine `a[[text]]` or cylinder `a[(text)]`, hexagon `a{{text}}`, parallelogram `a[/text/]` or `a[\\text\\]`, trapezoid `a[/text\\]` or `a[\\text/]`, asymmetric `a>text]`; edges `A --> B`, `A --- B`, `A -.-> B`, chains `A --> B --> C`, node lists `A & B --> C & D` (every listed node joins every other), labelled `A -->|text| B`, `A -- text --> B`, `A -. text .-> B`, `A -.->|text| B`; an edge whose separator carries no `>` (`A --- B`) draws no head at its target — the run's own line reaches the wall — and `A <-- B` draws the head at the source alone; arrowheads at both ends `A <--> B`; circle or cross end glyphs `A o--o B`, `A x--x B`, `A o-->o B`, `A x-->x B`, `A o-->x B`, `A --o B`, `A --x B`; each of them also with pipe labels: `A <-->|text| B`, `A o--o|text| B`, `A x--x|text| B`, `A o-->o|text| B`, `A x-->x|text| B`, `A o-->x|text| B`, `A --o|text| B`, `A --x|text| B`; dotted end glyphs `A <-.-> B`, `A o-.o B`, `A x-.x B`, `A o-.-> B`, `A x-.-> B`, with pipe labels `A <-.->|text| B`, `A o-.o|text| B`, `A x-.x|text| B`, `A o-.->|text| B`, `A x-.->|text| B`; thick links `A ==> B` and the headless `A === B`, labelled thick `A == text ==> B` and `A ==>|text| B`; `subgraph id [title]` closed by `end`, nested to any depth, `direction` inside honored; `style` and `classDef` lines accepted and ignored; `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text). State: `stateDiagram` or `stateDiagram-v2` top to bottom, `[*]` as the start and final pseudo-states, transitions `A --> B` and `A --> B: label`, aliases `state <id> as <alias>`, quoted-first aliases `state \"<text>\" as <id>` (the quoted text shows in place of the id), and description lines `<id>: <text>` (the alias or description shows in place of the id), composite `state id { ... }`, fork and join annotations `state <id> <<fork>>` and `state <id> <<join>>` drawn as a one-row bar, notes `note left of <id>: <text>` and `note right of <id>: <text>` drawn as a note row under their state's box. Sequence: `sequenceDiagram` or `sequence`, `participant x` and `participant x as alias`, `actor x` and `actor x as alias`, messages `A->B: text`, `A-->B: text`, `A->>B: text`, `A-->>B: text`, `autonumber`, notes `note over A, B: text`, `note left of A: text` and `note right of A: text`; frames `alt` with `else` branches, `opt`, `loop`, `par` with `and` branches, `break`, and `rect` (its colour argument ignored), nested to any depth, closed by `end`; activation suffixes `A->>+B: text` (activates the target) and `A->>-B: text` (deactivates the sender), standalone activation statements `activate <id>` (opens the bar) and `deactivate <id>` (closes it), participant lifecycle `create <id>` and `destroy <id>`, the keyword forms `create participant <id>`, `create actor <id>` (the actor keyword draws the face), `destroy participant <id>` and `destroy actor <id>`; a created lane needs no message (`create <id>` renders the lane and its box); `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text); an activation whose matching deactivation never lands rejects the block. Pie: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` rejects. Swimlanes: `swimlane` with the flowchart's optional direction, over the flowchart body (`subgraph id [title]` lanes closed by `end`, nodes and edges), drawn exactly as the flowchart's containers are. Usecase: `usecase` with the flowchart's optional direction, over flowchart nodes, `actor <id>` or `actor <id> as <text>`, `systemBoundary <id>` or `systemBoundary <id>[<title>]` containers closed by `end`, and flowchart edges. Architecture: `architecture-beta` or `architecture`, with `group <id>[(<icon>)][<label>]`, `service <id>[(<icon>)][<label>]` and `junction <id>` declarations whose `in <group>` names the container they draw in, and side-lettered edges `<a>:<X> -- <Y>:<b>` whose letters drop and whose `<` and `>` heads map to the flowchart's `---`, `-->`, `<--` and `<-->` forms; an icon drops and only the label draws. Agentflow: `agentflow` or `agentflow-beta` with the flowchart's optional direction, over flowchart nodes and edges, `flow <id>` or `flow <id>[<title>]` containers closed by `end`, `@{ shape: <alias> }` node tails — `task`, `tool`, `input`, `decision`, `refdoc` and `action` map to the engine's round, subroutine, leaning, curly, stadium and hexagon boxes — and the `-.-` headless dotted edge. Block: `block` or `block-beta` with a `columns <n>` line (required before the first block; `columns auto` rejects), blocks `a` or `a[label]` with an optional `:<n>` span, `space` cells, `block:<id>[:<span>]` composites closed by `end`, flowchart edges between boxes that share a row or a column drawn as a straight run and between boxes that share neither drawn as a one-bend elbow that leaves the source box centre and heads into the target box centre, and `style`/`classDef` lines accepted and ignored. Class: `classDiagram` or `classDiagram-v2` with `class <id>[\"<label>\"]` boxes, a `{ ... }` body whose lines become member rows and `Foo : member` lines, relations `<|--`, `--|>`, `*--`, `--*`, `o--`, `--o`, `-->`, `<--`, `..>`, `<..`, `--` and `..` drawn with their end glyphs, cardinalities folded into the edge label as `<left> · <right>`, and `note for <id> \"text\"` and floating `note \"text\"` rows, `namespace <name> { ... }` containers holding the classes, edges and notes inside them, and `~T~` generic text on titles and members drawn as written. ER: `erDiagram` with entity boxes and their `{ <type> <name> ... }` attribute rows as written, relations `<entity> <end>--<end> <entity> : <label>` whose ends are `||`, `|o`, `}o` and `}|` (and their mirrored right-side spellings) drawn with the bar, circle and crow's-foot glyphs, and `..` for a dotted relation. Requirement: `requirementDiagram` with `requirement`, `functionalRequirement`, `interfaceRequirement`, `performanceRequirement`, `physicalRequirement`, `designConstraint` and `element` boxes whose `{ ... }` field lines draw as written, each box titled with its kind and carrying its name as the first row, and `<a> - <rel> -> <b>` relations with `contains`, `copies`, `derives`, `satisfies`, `verifies`, `refines` or `traces`. C4: `C4Context`, `C4Container`, `C4Component`, `C4Dynamic` or `C4Deployment` with `Person`, `System`, `SystemDb`, `SystemQueue`, `Container`, `ContainerDb` and `ContainerQueue` boxes (and their `_Ext` forms) whose rows carry the label, a `Container`'s tech and the description, `System_Boundary(alias, <label>) { ... }`, `Enterprise_Boundary(alias, <label>) { ... }` and `Container_Boundary(alias, <label>) { ... }` containers, and `Rel(a, b, <label>)` edges — `BiRel` with an arrow at both ends, and the directed `Rel_R`, `Rel_L`, `Rel_B` and `Rel_D` forms with the side they name. Mindmap: `mindmap` with an indentation tree — the first line the root, each later line one level deeper where indented deeper, a sibling at the same indent, closing nesting where indented less — whose nodes are bare text, quoted text, `id[\"Label\"]` or round `(text)`, a `::icon(...)` suffix dropped, drawn with the root top-centre and its children alternating left and right on one rail a side. Gitgraph: `gitGraph` or `gitgraph` with `commit` (optional `id:`, `tag:`, `type:` and `order:` attributes — `type` and `order` accepted and ignored), `branch <name>`, `checkout <name>` and `merge <name>` (optional `id:`), drawn as a row per branch and a column per commit or merge, the id above the dot and the tag below. Timeline: `timeline` with period lines `<period> : <event> : <event>` — the text before the first `:` the period, the rest its events split on `:` and trimmed, a line without `:` a period with no events — drawn as a column per period in declaration order, its period in a header box over one plain text row per event, each band as wide as its longest line; `title <text>` and `section <text>` accept and draw nothing, and a colour statement rejects. TreeView: `treeView` or `treeView-beta` read from either input mode — indentation (tabs expanded to spaces first), or box-drawing connectors `├──`, `└──`, `┣━━` and `┗━━` whose connector column is the depth — drawn as one row per node, the root bare and every other row prefixed by `│ ` for each ancestor that has a later sibling and then `├─ ` or `└─ `, a trailing `/` and a quoted label drawn as written; the suffixes `:::class` and `icon(name)` accept and draw nothing, `## text` draws on its own row under the label, and a node that jumps more than one level rejects. Kanban: `kanban` with an indentation body — depth-1 lines name the columns and deeper lines the cards of the column before them, a line's `@{ ... }` suffix accepted and drawn as nothing, a quoted text and `id["Label"]` drawn as its label — drawn as one box per column side by side in declaration order, the column name the title row and one row per card under it. Any other source, or any unsupported line inside an accepted family, fails the call with a three-line error: `cannot render: <first statement>`, then `line <N>: <statement>` and `why: <reason>`."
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
        "swimlane" => (render_flowchart $content $width)
        "usecase" => (render_flowchart $content $width)
        "architecture" => (render_flowchart $content $width)
        "architecture-beta" => (render_flowchart $content $width)
        "agentflow" => (render_flowchart $content $width)
        "agentflow-beta" => (render_flowchart $content $width)
        "block" => (render_block $content $width)
        "block-beta" => (render_block $content $width)
        "stateDiagram" => (render_flowchart $content $width)
        "stateDiagram-v2" => (render_flowchart $content $width)
        "classDiagram" => (render_class $content $width)
        "classDiagram-v2" => (render_class $content $width)
        "erDiagram" => (render_er $content $width)
        "requirementDiagram" => (render_requirement $content $width)
        "C4Context" => (render_c4 $content $width)
        "C4Container" => (render_c4 $content $width)
        "C4Component" => (render_c4 $content $width)
        "C4Dynamic" => (render_c4 $content $width)
        "C4Deployment" => (render_c4 $content $width)
        "mindmap" => (render_mindmap $content $width)
        "gitGraph" => (render_gitgraph $content $width)
        "gitgraph" => (render_gitgraph $content $width)
        "timeline" => (render_timeline $content $width)
        "treeView" => (render_treeview $content $width)
        "treeView-beta" => (render_treeview $content $width)
        "kanban" => (render_kanban $content $width)
        "sequenceDiagram" => (render_sequence $content $width)
        "sequence" => (render_sequence $content $width)
        "pie" => (render_pie $content $width)
        _ => (fallback_card $content $width)
    }
}

# The statements a block's family is read from: one per line, each line split on
# `;`, trimmed, the empty ones and the `%%` comment lines dropped. Each statement
# carries the 1-based physical source line it was written on, so a header reject
# names the line the header sits on and not the top of the block. A leading
# frontmatter block is dropped first, and the lines it took still count.
def family_statements [content: string] {
    let body = (strip_frontmatter $content)
    let dropped = (($content | lines | length) - ($body | lines | length))
    $body
    | lines
    | enumerate
    | each { |row| {line: ($row.index + 1 + $dropped), statement: ($row.item | str trim)} }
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
            "swimlane" => (parse_flowchart $content)
            "usecase" => (parse_flowchart $content)
            "architecture" => (parse_flowchart $content)
            "architecture-beta" => (parse_flowchart $content)
            "agentflow" => (parse_flowchart $content)
            "agentflow-beta" => (parse_flowchart $content)
            "block" => (parse_block $content)
            "block-beta" => (parse_block $content)
            "stateDiagram" => (parse_flowchart $content)
            "stateDiagram-v2" => (parse_flowchart $content)
            "classDiagram" => (parse_class $content)
            "classDiagram-v2" => (parse_class $content)
            "erDiagram" => (parse_er $content)
            "requirementDiagram" => (parse_requirement $content)
            "C4Context" => (parse_c4 $content)
            "C4Container" => (parse_c4 $content)
            "C4Component" => (parse_c4 $content)
            "C4Dynamic" => (parse_c4 $content)
            "C4Deployment" => (parse_c4 $content)
            "mindmap" => (parse_mindmap $content)
            "gitGraph" => (parse_gitgraph $content)
            "gitgraph" => (parse_gitgraph $content)
            "timeline" => (parse_timeline $content)
            "treeView" => (parse_treeview $content)
            "treeView-beta" => (parse_treeview $content)
            "kanban" => (parse_kanban $content)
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
