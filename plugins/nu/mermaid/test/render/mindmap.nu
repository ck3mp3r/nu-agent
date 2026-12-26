# The mindmap family's cases: the indentation tree, the node forms, and the family's own
# arrangement — the root top-centre, the root's children alternating left and right, and
# each side's stacked boxes on one rail. This file is sourced into `test/render.nu` after
# the plugin itself, so every case here sees the same renderer and the same helpers. Run
# the suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# The root's children alternate sides in authored order: the first and third stand in the
# left column, the second and fourth in the right, each column on its own rail off the
# root's wall.
def test_mindmap_root_children_alternate_sides [] {
    let source = "mindmap\n root\n  one\n  two\n  three\n  four"
    let expected = "            ┌──────┐\n          ┌─│ root │─┐\n          │ └──────┘ │\n          │          │\n┌─────┐   │          │ ┌─────┐\n│ one │───┤          ├─│ two │\n└─────┘   │          │ └─────┘\n┌───────┐ │          │ ┌──────┐\n│ three │─┘          └─│ four │\n└───────┘              └──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A child's descendants stack under that child's box on its side, joined through the
# side's rail: `three` stands under `two`, one row of three below the next.
def test_mindmap_three_levels_stack_under_their_parent [] {
    let source = "mindmap\n root\n  one\n  two\n   three"
    let expected = "          ┌──────┐\n        ┌─│ root │─┐\n        │ └──────┘ │\n        │          │\n┌─────┐ │          │ ┌─────┐\n│ one │─┘          ├─│ two │\n└─────┘            │ └─────┘\n                   │ ┌───────┐\n                   └─│ three │\n                     └───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The node forms: `id["Label"]` draws its label, `(text)` draws the round form, a quoted
# line draws its text, and the `::icon` suffix is dropped from the label.
def test_mindmap_node_forms_and_icon_suffix [] {
    let source = "mindmap\n mindmap_root\n  id1[\"Label one\"]\n   (round node)\n   \"quoted text\"\n  id2::icon(fa fa-book)"
    let expected = "                  ┌──────────────┐\n                ┌─│ mindmap_root │\n                │ └──────────────┘\n                │\n┌───────────┐   │\n│ Label one │───┤\n└───────────┘   │\n┌────────────┐  │\n│ round node │──┤\n└────────────┘  │\n┌─────────────┐ │\n│ quoted text │─┤\n└─────────────┘ │\n┌─────┐         │\n│ id2 │─────────┘\n└─────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A single child stands on the left, its rail ending in the joint that meets its box.
def test_mindmap_single_child_on_the_left [] {
    let source = "mindmap\n root\n  (round)"
    let expected = "            ┌──────┐\n          ┌─│ root │\n          │ └──────┘\n          │\n┌───────┐ │\n│ round │─┘\n└───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The card's own lines are unchanged under a leading frontmatter block, and a reject
# inside the block still names the physical line the statement sits on.
def test_mindmap_frontmatter_keeps_physical_lines [] {
    let body = "mindmap\n root\n  one\n  two\n   three"
    assert equal (render ("---\ntitle: x\n---\n" + $body) 80) (render $body 80)
    let jumped = "---\ntitle: x\n---\nmindmap\n root\n  one\n      deep"
    assert error { render_mermaid $jumped }
    assert equal (rejection_of $jumped) "cannot render: mindmap\n  line 7: deep\n  why: the node deep jumps more than one level"
}

# A node indented more than one step past the line before it rejects, naming the node
# and the line it sits on.
def test_mindmap_indent_jump_rejects [] {
    let source = "mindmap\n root\n  one\n      deep"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: mindmap\n  line 4: deep\n  why: the node deep jumps more than one level"
}

# A shape form outside the accepted list rejects under the declared family.
def test_mindmap_unknown_shape_rejects [] {
    let source = "mindmap\n root\n  ((circled))"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: mindmap\n  line 3: ((circled))\n  why: not a recognizable mindmap statement"
    let hex = "mindmap\n root\n  {{hexagon}}"
    assert equal (rejection_of $hex) "cannot render: mindmap\n  line 3: {{hexagon}}\n  why: not a recognizable mindmap statement"
}

# A block with no node after its header rejects naming the header line.
def test_mindmap_empty_body_rejects [] {
    let source = "mindmap"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: mindmap\n  line 1: mindmap\n  why: no nodes declared"
}

# The tool call accepts the mindmap header and answers the render record.
def test_render_mermaid_accepts_the_mindmap_header [] {
    let source = "mindmap\n root\n  one\n  two\n   three"
    assert equal (render_mermaid $source) { result: "rendered" }
}
