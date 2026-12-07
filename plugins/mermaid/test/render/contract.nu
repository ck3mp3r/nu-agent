# The render core's contract cases: the width the host publishes, the fallback every
# undrawable source takes, the tool's own record and rejection, and the manifest the
# host loads. It is sourced into `test/render.nu` after the plugin itself, so every
# case here sees the same renderer and the same helpers. Run the suite from its
# entry file: `nu plugins/mermaid/test/render.nu`.

# The card is drawn at a width the host publishes; a width nothing has published
# yet reads as the default, and any positive width passes through untouched.
def test_width_reads_the_default [] {
    assert equal (normalize_width 0) 80
}

def test_width_passes_through [] {
    assert equal (normalize_width 100) 100
}

# The renderer's own entry reads the width through the same contract as the
# host's: a width of zero draws the default card, never a negative cell. The
# note plan is the source that used to reach the negative cell.
def test_render_zero_width_draws_the_default_card [] {
    let source = "sequenceDiagram\n participant p\n note over p: x"
    assert equal (render $source 0) (render $source 80)
}

def test_render_negative_width_draws_the_default_card [] {
    let source = "sequenceDiagram\n participant p\n note over p: x"
    assert equal (render $source -1) (render $source 80)
}

# An unknown dialect is never silently empty: the card says it did not render,
# then prints the source as it arrived, one line per row.
def test_unknown_dialect_falls_back [] {
    let source = "erDiagram\n  A ||--o{ B : has"
    let expected = "mermaid: unrendered — source follows\nerDiagram\n  A ||--o{ B : has"
    assert equal (render $source 80) $expected
}

def test_empty_content_falls_back [] {
    assert equal (render "" 80) "mermaid: unrendered — source follows"
}

# The tool is side-effect free: it answers the fixed record and writes nothing, so
# the render stays the preview's contract.
def test_render_mermaid_answers_the_render_record [] {
    let source = "graph TD; a-->b"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# The card the gate shows is the preview's own answer, drawn at the width the host
# published and stubbed here.
def test_render_mermaid_preview_renders_the_fallback_card [] {
    let content = "erDiagram\n  A ||--o{ B : has"
    let expected = "mermaid: unrendered — source follows\nerDiagram\n  A ||--o{ B : has"
    assert equal (render_mermaid_preview $content) $expected
}

# The message `render_mermaid` raises for a source, or `null` when the call
# answers the record instead.
def rejection_of [source: string] {
    try { render_mermaid $source; null } catch { |e| $e.msg }
}

# The tool fails the call for every source the dispatcher cannot draw, so the
# rejection is the model's to read rather than a success it cannot see through.
# The message names the block's first statement, then the offending statement with
# its number, then the reason the block was rejected.
def test_render_mermaid_rejects_an_unknown_dialect [] {
    let source = "erDiagram A ||--o{ B : has"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: erDiagram A ||--o{ B : has\n  line 1: erDiagram A ||--o{ B : has\n  why: unknown family"
}

# A leading blank line before the header shifts it down the source. The reject
# names the line the header sits on, not the top of the block; an unshifted header
# still reads line 1.
def test_render_mermaid_reports_the_shifted_header_line [] {
    let shifted = "\n\nflowchart XYZ\n A --> B"
    assert error { render_mermaid $shifted }
    assert equal (rejection_of $shifted) "cannot render: flowchart XYZ\n  line 3: flowchart XYZ\n  why: unknown direction XYZ"
    let unknown = "\nerDiagram A ||--o{ B : has"
    assert equal (rejection_of $unknown) "cannot render: erDiagram A ||--o{ B : has\n  line 2: erDiagram A ||--o{ B : has\n  why: unknown family"
    let identity = "flowchart XYZ\n A --> B"
    assert equal (rejection_of $identity) "cannot render: flowchart XYZ\n  line 1: flowchart XYZ\n  why: unknown direction XYZ"
}

# The block's own node set rejects through the shared container pass: a state
# diagram that declares no state names the header's physical line there too.
def test_render_mermaid_reports_the_shifted_state_header_line [] {
    let shifted = "\nstateDiagram-v2"
    assert error { render_mermaid $shifted }
    assert equal (rejection_of $shifted) "cannot render: stateDiagram-v2\n  line 2\n  why: no nodes declared"
    let identity = "stateDiagram-v2"
    assert equal (rejection_of $identity) "cannot render: stateDiagram-v2\n  line 1\n  why: no nodes declared"
}

# A source with no statement at all has no header to name.
def test_render_mermaid_rejects_an_empty_source [] {
    assert error { render_mermaid "" }
    assert equal (rejection_of "") "cannot render: \n  line 1\n  why: empty source"
}

# One rejected line inside an accepted family fails the call the same way: the
# family's parse throws at the line it rejects, and the tool names it.
def test_render_mermaid_rejects_a_rejected_flowchart_line [] {
    let source = "graph TD\n  [*] --> A"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: graph TD\n  line 2: [*] --> A\n  why: not a recognizable graph statement"
}

# The reject names the family the header declared, not the one the parser reads
# every flowchart block through: a state diagram's line is not a flowchart line.
def test_render_mermaid_names_the_declared_family [] {
    let source = "stateDiagram-v2\n  state a"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: stateDiagram-v2\n  line 2: state a\n  why: not a recognizable stateDiagram-v2 statement"
}

# A `;` writes two statements on one source line. The reject names that physical
# line, not the statement's index in the split list.
def test_render_mermaid_reports_the_physical_line [] {
    let source = "flowchart TB\n  A --> B; A <---> C"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: flowchart TB\n  line 2: A <---> C\n  why: not a recognizable flowchart statement"
}

# A scope that never closes names the statement that opened it, so the block that
# rejected the call is not left for the reader to guess.
def test_flowchart_subgraph_never_closed_names_its_opener [] {
    let source = "flowchart TB\n  subgraph s\n  A --> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: flowchart TB\n  line 2: subgraph s\n  why: subgraph never closed"
}

def test_state_composite_never_closed_names_its_opener [] {
    let source = "stateDiagram-v2\n  state a {\n  A --> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: stateDiagram-v2\n  line 2: state a {\n  why: composite state never closed"
}

def test_render_mermaid_rejects_a_rejected_sequence_line [] {
    let source = "sequenceDiagram\n  participant A\n  A->>+B: x"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: sequenceDiagram\n  line 3: A->>+B: x\n  why: activation never closed"
}

def test_render_mermaid_rejects_a_rejected_pie_row [] {
    let source = "pie title Pets\n  \"Dogs\": -6"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: pie title Pets\n  line 2: \"Dogs\": -6\n  why: the value is negative"
}

# The manifest is the contract the host loads: the plugin keeps its name, and the
# one tool it declares takes the source and nothing else.
def test_manifest_declares_render_mermaid [] {
    let manifest = (plugin_manifest)
    assert equal $manifest.name "mermaid"
    let tools = ($manifest.tools)
    assert equal ($tools | length) 1
    let tool = ($tools | first)
    assert equal $tool.name "render_mermaid"
    assert equal $tool.description "Render the mermaid diagram source into a character-cell card the terminal draws; the call writes nothing. Flowchart: `graph` or `flowchart` with direction TB (or TD), BT, LR, RL; node text square `a[text]`, round `a(text)` or curly `a{text}`, stadium `a([text])`, subroutine `a[[text]]` or cylinder `a[(text)]`, hexagon `a{{text}}`, parallelogram `a[/text/]` or `a[\\text\\]`, trapezoid `a[/text\\]` or `a[\\text/]`, asymmetric `a>text]`; edges `A --> B`, `A --- B`, `A -.-> B`, chains `A --> B --> C`, node lists `A & B --> C & D` (every listed node joins every other), labelled `A -->|text| B`, `A -- text --> B`, `A -. text .-> B`, `A -.->|text| B`; arrowheads at both ends `A <--> B`; circle or cross end glyphs `A o--o B`, `A x--x B`, `A o-->o B`, `A x-->x B`, `A o-->x B`, `A --o B`, `A --x B`; each of them also with pipe labels: `A <-->|text| B`, `A o--o|text| B`, `A x--x|text| B`, `A o-->o|text| B`, `A x-->x|text| B`, `A o-->x|text| B`, `A --o|text| B`, `A --x|text| B`; dotted end glyphs `A <-.-> B`, `A o-.o B`, `A x-.x B`, `A o-.-> B`, `A x-.-> B`, with pipe labels `A <-.->|text| B`, `A o-.o|text| B`, `A x-.x|text| B`, `A o-.->|text| B`, `A x-.->|text| B`; thick links `A ==> B` and `A === B`, labelled thick `A == text ==> B` and `A ==>|text| B`; `subgraph id [title]` closed by `end`, nested to any depth, `direction` inside honored; `style` and `classDef` lines accepted and ignored; `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text). State: `stateDiagram-v2` top to bottom, `[*]` as the start and final pseudo-states, transitions `A --> B` and `A --> B: label`, aliases `state <id> as <alias>`, quoted-first aliases `state \"<text>\" as <id>` (the quoted text shows in place of the id), and description lines `<id>: <text>` (the alias or description shows in place of the id), composite `state id { ... }`, fork and join annotations `state <id> <<fork>>` and `state <id> <<join>>` drawn as a one-row bar, notes `note left of <id>: <text>` and `note right of <id>: <text>` drawn as a note row under their state's box. Sequence: `sequenceDiagram` or `sequence`, `participant x` and `participant x as alias`, `actor x` and `actor x as alias`, messages `A->B: text`, `A-->B: text`, `A->>B: text`, `A-->>B: text`, `autonumber`, notes `note over A, B: text`, `note left of A: text` and `note right of A: text`; frames `alt` with `else` branches, `opt`, `loop`, `par` with `and` branches, `break`, and `rect` (its colour argument ignored), nested to any depth, closed by `end`; activation suffixes `A->>+B: text` (activates the target) and `A->>-B: text` (deactivates the sender), standalone activation statements `activate <id>` (opens the bar) and `deactivate <id>` (closes it), participant lifecycle `create <id>` and `destroy <id>`, the keyword forms `create participant <id>`, `create actor <id>` (the actor keyword draws the face), `destroy participant <id>` and `destroy actor <id>`; a created lane needs no message (`create <id>` renders the lane and its box); `%%` comment lines are accepted (a `%%` line is a comment; a `%%` inside a label is text); an activation whose matching deactivation never lands rejects the block. Pie: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` rejects. Any other source, or any unsupported line inside an accepted family, fails the call with a three-line error: `cannot render: <first statement>`, then `line <N>: <statement>` and `why: <reason>`."
    assert equal $tool.preview "render_mermaid_preview"
    assert equal $tool.redraw true
    assert equal $tool.parameters.required ["content"]
    assert equal ($tool.parameters.properties | columns) ["content"]
}
