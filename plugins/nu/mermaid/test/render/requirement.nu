# The requirement family's cases: typed requirement and element boxes with their field
# rows, the kind as each box's title and the name as its first row, and the relation
# edges between them. This file is sourced into `test/render.nu` after the plugin
# itself, so every case here sees the same renderer and the same helpers. Run the
# suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# A requirement box draws its kind as the title row, its name as the first row, and one
# row per field line as written.
def test_requirement_box_field_rows [] {
    let source = "requirementDiagram\n requirement test_req {\n  id: 1\n  text: the test text.\n  risk: high\n  verifymethod: analysis\n }"
    let expected = "┌────────────────────────┐\n│ requirement            │\n│        test_req        │\n│         id: 1          │\n│  text: the test text.  │\n│       risk: high       │\n│ verifymethod: analysis │\n└────────────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An element box carries its own kind as the title and its `type` field as a row, and a
# `satisfies` relation draws the arrow into the target box.
def test_requirement_element_box_and_satisfies_relation [] {
    let source = "requirementDiagram\n requirement test_req {\n  id: 1\n  text: the test.\n }\n element test_entity {\n  type: simulation\n }\n test_req - satisfies -> test_entity"
    let expected = "┌─────────────────┐\n│ requirement     │\n│    test_req     │\n│      id: 1      │\n│ text: the test. │\n└────────┬────────┘\n         │\n         ▼\n┌──────────────────┐\n│ element          │\n│   test_entity    │\n│ type: simulation │\n└──────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A chain of two relations layers the boxes in order, each relation an arrow into the
# box below it.
def test_requirement_two_relation_chain [] {
    let source = "requirementDiagram\n requirement a {\n  id: 1\n }\n requirement b {\n  id: 2\n }\n requirement c {\n  id: 3\n }\n a - contains -> b\n b - derives -> c"
    let expected = "┌─────────────┐\n│ requirement │\n│      a      │\n│    id: 1    │\n└──────┬──────┘\n       │\n       ▼\n┌─────────────┐\n│ requirement │\n│      b      │\n│    id: 2    │\n└──────┬──────┘\n       │\n       ▼\n┌─────────────┐\n│ requirement │\n│      c      │\n│    id: 3    │\n└─────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A box kind outside the accepted list rejects under the declared family.
def test_requirement_unknown_kind_rejects [] {
    let source = "requirementDiagram\n widget x {\n  id: 1\n }"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: requirementDiagram\n  line 2: widget x {\n  why: not a recognizable requirementDiagram statement"
}

# A relation verb outside the accepted list rejects under the declared family.
def test_requirement_unknown_relation_verb_rejects [] {
    let source = "requirementDiagram\n requirement a {\n  id: 1\n }\n requirement b {\n  id: 2\n }\n a - likes -> b"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: requirementDiagram\n  line 8: a - likes -> b\n  why: not a recognizable requirementDiagram statement"
}

# A brace the block never closes rejects naming the opener, and a close with no box
# open rejects naming its own line.
def test_requirement_unpaired_brace_rejects [] {
    let source = "requirementDiagram\n requirement a {\n  id: 1"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: requirementDiagram\n  line 2: requirement a {\n  why: box never closed"
    let stray = "requirementDiagram\n }"
    assert equal (rejection_of $stray) "cannot render: requirementDiagram\n  line 2: }\n  why: no box to close"
}

# A relation naming an id no statement declared rejects naming that id.
def test_requirement_undeclared_id_rejects [] {
    let source = "requirementDiagram\n requirement test_req {\n  id: 1\n }\n test_req - verifies -> test_entity"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: requirementDiagram\n  line 5: test_req - verifies -> test_entity\n  why: the id test_entity is not declared"
}

# A relation connecting an id to itself rejects rather than drawing a corrupted card.
def test_requirement_self_relation_rejects [] {
    let source = "requirementDiagram\n requirement a {\n  id: 1\n }\n a - satisfies -> a"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: requirementDiagram\n  line 5: a - satisfies -> a\n  why: the edge connects a to itself"
}

# The tool call accepts the requirement header and answers the render record.
def test_render_mermaid_accepts_the_requirement_header [] {
    let source = "requirementDiagram\n requirement test_req {\n  id: 1\n  text: the test.\n }\n test_req - verifies -> test_entity"
    let rejected = (try { render_mermaid $source; "rendered" } catch { |e| $e.msg })
    assert equal $rejected "cannot render: requirementDiagram\n  line 6: test_req - verifies -> test_entity\n  why: the id test_entity is not declared"
    let declared = "requirementDiagram\n requirement test_req {\n  id: 1\n }\n element test_entity {\n  type: simulation\n }\n test_req - verifies -> test_entity"
    assert equal (render_mermaid $declared) { result: "rendered" }
}
