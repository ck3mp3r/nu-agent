# The frontmatter cases: a leading YAML frontmatter block rides the source unread,
# so every family reads the block from the first statement after the closing line.
# This file is sourced into `test/render.nu` after the plugin itself, so every case
# here sees the same renderer and the same helpers. Run the suite from its entry
# file: `nu plugins/nu/mermaid/test/render.nu`.

# A flowchart block under frontmatter renders: the open line, the body and the close
# line are dropped and the header reads from the statement after them.
def test_frontmatter_flowchart_renders [] {
    let source = "---\ntitle: x\n---\nflowchart TB\n A --> B"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# The same holds for the sequence family.
def test_frontmatter_sequence_renders [] {
    let source = "---\ntitle: x\n---\nsequenceDiagram\n participant A\n A->>B: hi"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# And for the pie family.
def test_frontmatter_pie_renders [] {
    let source = "---\ntitle: x\n---\npie\n \"Dogs\": 2"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# An empty `---\n---` block drops too: the family reads from the next statement.
def test_frontmatter_empty_block_drops [] {
    let source = "---\n---\nflowchart TB\n A --> B"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# An open `---` line with no closing line is not frontmatter: every statement is
# ordinary, so the open line reads as the header the block rejects on.
def test_frontmatter_unclosed_open_line_is_a_statement [] {
    let source = "---\ntitle: x\nflowchart TB\n A --> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: ---\n  line 1: ---\n  why: unknown family"
}

# A reject inside the block names the physical line the statement sits on in the
# whole source, frontmatter included, not its position under the stripped block.
def test_frontmatter_flowchart_line_reject_names_the_physical_line [] {
    let source = "---\ntitle: x\n---\ngraph TD\n  [*] --> A"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: graph TD\n  line 5: [*] --> A\n  why: not a recognizable graph statement"
}

# The pie reader carries the physical line the same way.
def test_frontmatter_pie_row_reject_names_the_physical_line [] {
    let source = "---\ntitle: Pets\n---\npie title Pets\n  \"Dogs\": -6"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: pie title Pets\n  line 5: \"Dogs\": -6\n  why: the value is negative"
}

# The card a flowchart block under frontmatter draws is the card its same body
# without frontmatter draws, byte for byte.
def test_frontmatter_flowchart_card_matches_bare [] {
    let body = "flowchart TB\n A --> B"
    let source = "---\ntitle: x\n---\n" + $body
    assert equal (render $source 80) (render $body 80)
}

# The same byte-identity for the sequence family.
def test_frontmatter_sequence_card_matches_bare [] {
    let body = "sequenceDiagram\n participant A\n A->>B: hi"
    let source = "---\ntitle: x\n---\n" + $body
    assert equal (render $source 80) (render $body 80)
}

# And for the pie family.
def test_frontmatter_pie_card_matches_bare [] {
    let body = "pie title Pets\n\"Dogs\": 6\nCats: 4"
    let source = "---\ntitle: x\n---\n" + $body
    assert equal (render $source 40) (render $body 40)
}

# A block with no renderer still falls back to the source as it arrived, and the
# frontmatter rides the fallback card with it.
def test_frontmatter_unrendered_falls_back_with_source [] {
    let source = "---\ntitle: x\n---\ngantt\n  title A plan"
    let expected = "mermaid: unrendered — source follows\n---\ntitle: x\n---\ngantt\n  title A plan"
    assert equal (render $source 80) $expected
}
