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
# The message names the block's first statement.
def test_render_mermaid_rejects_an_unknown_dialect [] {
    let source = "erDiagram A ||--o{ B : has"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: erDiagram A ||--o{ B : has"
}

# A source with no statement at all has no header to name.
def test_render_mermaid_rejects_an_empty_source [] {
    assert error { render_mermaid "" }
    assert equal (rejection_of "") "cannot render: "
}

# One rejected line inside an accepted family fails the call the same way: the
# family's parse is the condition the renderer falls back on.
def test_render_mermaid_rejects_a_rejected_flowchart_line [] {
    let source = "graph TD\n  [*] --> A"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: graph TD"
}

def test_render_mermaid_rejects_a_rejected_sequence_line [] {
    let source = "sequenceDiagram\n  participant A\n  note over A: hi"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: sequenceDiagram"
}

def test_render_mermaid_rejects_a_rejected_pie_row [] {
    let source = "pie title Pets\n  \"Dogs\": -6"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: pie title Pets"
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
    assert equal $tool.description "Render the mermaid diagram source into a character-cell card. Flowchart family: `graph` or `flowchart` with direction LR, RL, TB or BT (`TD` reads as TB; no direction is top to bottom), with `subgraph` containers closed by `end` — bare or `[<title>]`-titled, nested to any depth, `direction` keywords inside honored — and edges among members, outside nodes and container ids. State family: `stateDiagram-v2`, top to bottom, `[*]` drawn as the start and final pseudo-states, with labeled transitions, including composite states. Sequence family: `sequenceDiagram` or `sequence` with participants and `A->B: text` messages over `->`, `-->`, `->>`, `-->>`; activation suffixes, notes, and alt or loop frames reject the block. Pie family: `pie` or `pie title <text>` with `<label>: <number>` rows; `showData` is not accepted. Any other source, or any unsupported line inside an accepted family, fails the call with `cannot render:` and the block's first statement."
    assert equal $tool.preview "render_mermaid_preview"
    assert equal $tool.redraw true
    assert equal $tool.parameters.required ["content"]
    assert equal ($tool.parameters.properties | columns) ["content"]
}
