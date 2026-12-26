# The flowchart family's `&`-list cases: a statement names several endpoints on
# one side of its separator, and every endpoint on that side joins every endpoint
# on the other. The expansion is the parser's own, so the card a list draws is the
# card the same edges written one per statement draw. `&` inside a bracket, paren
# or brace is label text and never splits, and a state diagram has no list at all,
# so its block rejects. It is sourced into `test/render.nu` after the plugin
# itself. Run the suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# `A & B --> C` names two sources for one target: the pair A→C and the pair B→C,
# drawn as the fan-in the two edges written separately draw.
def test_flowchart_lists_source_two_targets [] {
    let source = "flowchart TB\n  A & B --> C"
    let expected = "┌───┐  ┌───┐\n│ A │  │ B │\n└─┬─┘  └─┬─┘\n  ├──────┘\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A list on both sides is the cross product: `A & B --> C & D` names four edges,
# and the two layers keep one column per endpoint.
def test_flowchart_lists_cross_product_four [] {
    let source = "flowchart TB\n  A & B --> C & D"
    let expected = "┌───┐  ┌───┐\n│ A │  │ B │\n└─┬─┘  └─┬─┘\n  ├──────┤\n  ▼      ▼\n┌───┐  ┌───┐\n│ C │  │ D │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bare `A & B` names no edge: it declares the two nodes, side by side.
def test_flowchart_lists_bare_declaration [] {
    let source = "flowchart TB\n  A & B"
    let expected = "┌───┐  ┌───┐\n│ A │  │ B │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bare `A & B` inside a `subgraph` claims both ids for that container: the list
# is what puts both boxes inside the wall.
def test_flowchart_lists_in_a_subgraph [] {
    let source = "flowchart TB\n  subgraph one\n    A & B\n  end\n  A --> C"
    let expected = "┌─ one ────────┐\n│ ┌───┐  ┌───┐ │\n│ │ A │  │ B │ │\n│ └───┘  └───┘ │\n└──────┬───────┘\n  ┌────┘\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A container id may not also be declared a member, and a list declares every one
# of its groups: `subgraph A` holding `A & B` names its own wall as a member, so
# the block rejects instead of drawing a wall that swallows the namesake box.
def test_flowchart_lists_subgraph_namesake_stays_rejected [] {
    let source = "flowchart TB\n  subgraph A\n    A & B\n  end"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  subgraph A\n    A & B\n  end"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A labelled separator keeps its text on every pair it produces, so both edges
# carry `t`.
def test_flowchart_lists_label_on_every_pair [] {
    let source = "flowchart TB\n  A & B -->|t| C"
    let expected = "┌───┐  ┌───┐\n│ A │  │ B │\n└─┬─┘  └─┬─┘\n  ├──────┘\n  ▼ t\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A dotted separator produces the same cross product, and each pair keeps the
# dotted run.
def test_flowchart_lists_dotted_source_list [] {
    let source = "flowchart TB\n  A & B -.-> C"
    let expected = "┌───┐  ┌───┐\n│ A │  │ B │\n└─┬─┘  └─┬─┘\n  ├┄┄┄┄┄┄┘\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `&` inside a bracket is the label's own text: `A[x&y] --> B` is one edge, and
# the node it leaves reads `x&y`.
def test_flowchart_lists_label_amp_stays_text [] {
    let source = "flowchart TB\n  A[x&y] --> B"
    let expected = "┌─────┐\n│ x&y │\n└──┬──┘\n  ┌┘\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A state diagram has no `&` list, so a statement carrying one rejects its whole
# block: the card carries the source verbatim.
def test_flowchart_lists_state_stays_rejected [] {
    let source = "stateDiagram-v2\n  A & B --> C"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  A & B --> C"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A chain of more than one separator is no shape this expansion expresses, so a
# list inside one stays unaccepted rather than answering a guess.
def test_flowchart_lists_chain_with_list_stays_rejected [] {
    let source = "flowchart TB\n  A & B --> C --> D"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  A & B --> C --> D"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A hyphen is one of the id characters the endpoint grammar admits, so it never
# hides a statement from the collision rule: `subgraph my-app` holding a bare
# `my-app` names its own wall as a member, and the block rejects instead of
# drawing the wall with its namesake member dropped.
def test_flowchart_lists_hyphenated_container_rejects [] {
    let source = "flowchart TB\n  subgraph my-app\n    my-app\n  end"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  subgraph my-app\n    my-app\n  end"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A hyphen in label text is that label's own, never part of the id it labels: the
# id `a` still collides with `subgraph a`, so `a[foo-bar]` rejects the block.
def test_flowchart_lists_hyphenated_label_rejects [] {
    let source = "flowchart TB\n  subgraph a\n    b\n  end\n  a[foo-bar]"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  subgraph a\n    b\n  end\n  a[foo-bar]"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A list declares every member it names, and one hyphenated label hides none of
# them: `A[foo-bar] & B` inside `subgraph A` names its own wall, so the whole
# block rejects.
def test_flowchart_lists_amp_list_hyphen_rejects [] {
    let source = "flowchart TB\n  subgraph A\n    A[foo-bar] & B\n  end"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  subgraph A\n    A[foo-bar] & B\n  end"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bare `--` declares a node whose id is `--`: the id characters admit the dash,
# so the bare scan reads the statement as the node it names and the card draws it.
def test_bare_dash_node_declares [] {
    let source = "flowchart TB\n  --"
    let expected = "┌────┐\n│ -- │\n└────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
