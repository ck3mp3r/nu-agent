# The flowchart family's chain, label, fan, cycle, direction, grapheme and
# narrow-width cases: the picture a plainly layered block draws, and the ladder it
# walks when the card is too narrow for it. It is sourced into `test/render.nu`
# after the plugin itself, so every case here sees the same renderer and the same
# helpers. Run the suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# A three-node chain flows left to right: one column per layer, each arrow in the
# gutter between two of them.
def test_flowchart_lr_chain [] {
    let source = "graph LR\n  A --> B\n  B --> C"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ A │─▶│ B │─▶│ C │\n└───┘  └───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same chain named top to bottom: one row per layer, the arrow vertical.
def test_flowchart_tb_chain [] {
    let source = "graph TB\n  A --> B\n  B --> C"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An edge label keeps its text, in both of mermaid's forms, above the arrow it
# names.
def test_flowchart_edge_labels [] {
    let source = "graph LR\n  A -->|yes| B\n  B -- no --> C"
    let expected = "┌───┐ yes ┌───┐ no ┌───┐\n│ A │────▶│ B │───▶│ C │\n└───┘     └───┘    └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Bracket, paren and brace all name a node's label; the shape itself is not drawn.
def test_flowchart_node_labels [] {
    let source = "graph LR\n  A[Start] --> B(Process)\n  B --> C{End}"
    let expected = "┌───────┐  ┌─────────┐  ┌─────┐\n│ Start │─▶│ Process │─▶│ End │\n└───────┘  └─────────┘  └─────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# One source, three targets: the gutter carries a bus and an arrowhead for each.
def test_flowchart_fan_out [] {
    let source = "graph LR\n  A --> B\n  A --> C\n  A --> D"
    let expected = "       ┌───┐\n     ┌▶│ B │\n     │ └───┘\n     │\n┌───┐│ ┌───┐\n│ A │┼▶│ C │\n└───┘│ └───┘\n     │\n     │ ┌───┐\n     └▶│ D │\n       └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Three sources, one target: the same bus, read the other way.
def test_flowchart_fan_in [] {
    let source = "graph LR\n  B --> A\n  C --> A\n  D --> A"
    let expected = "┌───┐\n│ B │┐\n└───┘│\n     │\n┌───┐│ ┌───┐\n│ C │┼▶│ A │\n└───┘│ └───┘\n     │\n┌───┐│\n│ D │┘\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A cycle still layers like the chain it holds: the closing edge is no longer a
# layer step, so it is drawn on a rail below the boxes.
def test_flowchart_cycle [] {
    let source = "graph LR\n  A --> B\n  B --> C\n  C --> A"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ A │─▶│ B │─▶│ C │\n└───┘  └───┘  └─┬─┘\n  ▲             │\n  └─────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Right to left is the left-to-right layout mirrored: the first layer sits on the
# right, and every arrow points back into it.
def test_flowchart_direction_rl [] {
    let source = "graph RL\n  A --> B\n  B --> C"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ C │◀─│ B │◀─│ A │\n└───┘  └───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Bottom to top is the top-to-bottom layout mirrored: the first layer sits at the
# bottom, and every arrow points up.
def test_flowchart_direction_bt [] {
    let source = "graph BT\n  A --> B\n  B --> C"
    let expected = "┌───┐\n│ C │\n└───┘\n  ▲\n  │\n┌─┴─┐\n│ B │\n└───┘\n  ▲\n  │\n┌─┴─┐\n│ A │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `TD` is mermaid's own name for `TB`, so a header naming either draws the picture
# the top-to-bottom golden pins, under both family keywords.
def test_flowchart_direction_td [] {
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ C │\n└───┘"
    let graph = (render "graph TD\n  A --> B\n  B --> C" 80)
    assert equal $graph $expected
    assert_card_fits $graph 80
    let flowchart = (render "flowchart TD\n  A --> B\n  B --> C" 80)
    assert equal $flowchart $expected
    assert_card_fits $flowchart 80
}

# A label whose glyph is several code points is one cell wide: the layout measures
# it by grapheme, so it places it by grapheme too. In the last column a cell written
# past the grid is a crash, not a smudge.
def test_flowchart_grapheme_label [] {
    let source = "graph LR\n  A --> B[👨‍👩‍👧]"
    let expected = "┌───┐  ┌───┐\n│ A │─▶│ 👨‍👩‍👧 │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An LR block whose tightest horizontal row is still too wide turns vertical: the
# gutter between boxes is spent first (2 → 1 → 0 cells), then the whole chain is
# stacked box over box, and every line still fits the card it was given.
def test_flowchart_lr_vertical_swap [] {
    let source = "graph LR\n  A[Alpha] --> B[Bravo]\n  B --> C[Charlie]\n  C --> D[Delta]\n  D --> E[Echo]"
    let expected = "┌───────┐\n│ Alpha │\n└───┬───┘\n    │\n    ▼\n┌───────┐\n│ Bravo │\n└───┬───┘\n    └┐\n     ▼\n┌─────────┐\n│ Charlie │\n└────┬────┘\n    ┌┘\n    ▼\n┌───────┐\n│ Delta │\n└───┬───┘\n   ┌┘\n   ▼\n┌──────┐\n│ Echo │\n└──────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# The swap is the last layout the ladder has: a label that still cannot fit its
# box is cut with `…`, one character of it kept, so a narrow card still names the
# box it draws and never draws past its width.
def test_flowchart_lr_label_truncation [] {
    let source = "graph LR\n  A --> B[DeploymentPipeline]"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  └──┐\n     ▼\n┌──────────┐\n│ Deploym… │\n└──────────┘"
    let card = (render $source 12)
    assert equal $card $expected
    assert_card_fits $card 12
}

# A block one cell too wide loses a cell of its gutter, not its horizontal shape.
# At one cell the junction glyph and the arrowhead want the same cell, and the
# arrowhead takes it, so the row still reads as a link between the two boxes.
def test_flowchart_lr_gutter_shrink [] {
    let source = "graph LR\n  A[Alpha] --> B[Bravo]"
    let expected = "┌───────┐ ┌───────┐\n│ Alpha │▶│ Bravo │\n└───────┘ └───────┘"
    let card = (render $source 19)
    assert equal $card $expected
    assert_card_fits $card 19
}

# An edge whose two ends carry the same id rejects at parse naming the statement and
# its physical line: a self-edge is never drawn, whichever flow family reads it.
def test_flowchart_self_edge_rejects [] {
    let source = "flowchart TB\n A --> A"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: flowchart TB\n  line 2: A --> A\n  why: the edge connects A to itself"
}

# A chain that turns back on itself rejects at the chain's physical line, naming the
# node the chain joins to itself.
def test_flowchart_self_edge_in_a_chain_rejects [] {
    let source = "flowchart TB\n A --> B\n A --> A --> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: flowchart TB\n  line 3: A --> A --> B\n  why: the edge connects A to itself"
}
