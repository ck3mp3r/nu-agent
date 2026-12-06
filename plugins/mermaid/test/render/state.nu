# The state family's cases: `stateDiagram-v2` draws top to bottom, its `[*]`
# endpoints as the start and final pseudo-states, and the label a transition trails
# after its colon beside the arrowhead that transition lands. It is sourced into
# `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/mermaid/test/render.nu`.

# A state diagram flows top to bottom: its `[*]` endpoints are the initial and
# final pseudo-states, drawn as the filled and haloed circles.
def test_state_start_and_final [] {
    let source = "stateDiagram-v2\n  [*] --> s1\n  s1 --> s2\n  s2 --> [*]"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌────┐\n│ s1 │\n└────┘\n  │\n  ▼\n┌────┐\n│ s2 │\n└────┘\n  │\n  ▼\n┌───┐\n│ ◉ │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A transition leaves its box by the chain convention: the box's bottom border
# stays whole, the vertical starts one row below it at the box's own center
# column, and the arrowhead stands in the row under the vertical. No glyph joins
# the vertical to a border joint, so no state card ever draws a `┴`. The label
# rides the head's row beside the arrowhead, and the unlabeled twin draws the same
# card without the text, at every width the card fits.
def test_state_connector_draws_the_chain_convention [] {
    let source = "stateDiagram-v2\n    Running --> Next: finish"
    let expected = "┌─────────┐\n│ Running │\n└─────────┘\n     │\n     ▼ finish\n┌──────┐\n│ Next │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let twin = (render "stateDiagram-v2\n    Running --> Next" 80)
    assert equal $twin ($card | str replace --all " finish" "")
    assert not ($twin | str contains "┴")
    assert not ($card | str contains "┴")
    for width in [40 60] {
        assert equal (render $source $width) $card
    }
}

# A transition label follows the colon its statement carries, spaced or not, and
# is drawn on the row of its arrowhead beside the `▼` it names. A label that ends
# on a `[*]` endpoint works the same way: the pseudo-state is named before the
# edge is read, so the label never stands between the endpoint and its marker.
def test_state_transition_labels [] {
    let source = "stateDiagram-v2\n  [*] --> s1:start\n  s1 --> s2 : next\n  s2 --> [*]: done"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼ start\n┌────┐\n│ s1 │\n└────┘\n  │\n  ▼ next\n┌────┐\n│ s2 │\n└────┘\n  │\n  ▼ done\n┌───┐\n│ ◉ │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A label too long for the cells beside its arrowhead is cut to the run it owns
# and ends with `…`: the run stops a cell short of the arrowhead that follows it,
# so a long label never reaches the head of the next box.
def test_state_transition_label_truncation [] {
    let source = "stateDiagram-v2\n  [*] --> s1\n  s1 --> s2: averylongtransitionname\n  s1 --> s3"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌────┐\n│ s1 │\n└────┘\n  ├───────┐\n  ▼ aver… ▼\n┌────┐  ┌────┐\n│ s2 │  │ s3 │\n└────┘  └────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A labelled transition on a rank-skip rail takes the cells of the rail's own run,
# between the boxes' edge and the channel it turns into. The run leaves a cell of
# dash either side of the label, and the rail's descent never crosses it.
def test_state_transition_rail_label [] {
    let source = "stateDiagram-v2\n  [*] --> s1\n  s1 --> s2\n  s2 --> [*]: done\n  s2 --> x1\n  s2 --> y1\n  x1 --> x2\n  y1 --> y2\n  x2 --> [*]\n  y2 --> [*]"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌────┐\n│ s1 │\n└────┘\n  │\n  ▼\n┌────┐\n│ s2 │────done─┐\n└────┘         │\n  ├───────┐    │\n  ▼       ▼    │\n┌────┐  ┌────┐ │\n│ x1 │  │ y1 │ │\n└────┘  └────┘ │\n  │       │    │\n  ▼       ▼    │\n┌────┐  ┌────┐ │\n│ x2 │  │ y2 │ │\n└────┘  └────┘ │\n  ├───────┘    │\n  ▼            │\n┌───┐          │\n│ ◉ │◀─────────┘\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The colon of a box label keeps naming the box: a statement whose endpoints carry
# a colon of their own has no transition label to split off, so `A[x: y]` still
# draws the box it names. A statement that pairs a flowchart label form with a
# colon suffix, and one that puts a colon label on a chain, name no single
# transition to hang the text on, so each still rejects its whole block.
def test_state_transition_label_forms_stay_unsupported [] {
    let piped = "mermaid: unrendered — source follows\nstateDiagram-v2\n  s1 -->|t| s2: done"
    assert equal (render "stateDiagram-v2\n  s1 -->|t| s2: done" 80) $piped
    let dashed = "mermaid: unrendered — source follows\nstateDiagram-v2\n  s1 -- t --> s2: done"
    assert equal (render "stateDiagram-v2\n  s1 -- t --> s2: done" 80) $dashed
    let chained = "mermaid: unrendered — source follows\nstateDiagram-v2\n  s1 --> s2 --> s3: go"
    assert equal (render "stateDiagram-v2\n  s1 --> s2 --> s3: go" 80) $chained
    let expected = "┌──────┐\n│ x: y │\n└──────┘\n   │\n   ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render "stateDiagram-v2\n  A[x: y] --> B" 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A rail whose way along its source's row is blocked turns down before the box and
# carries its label on the row it turns into, between the corner that starts the
# run and the channel that ends it. The cells on either side of the text stay dash,
# and the arrowhead back into the source keeps the cell past its border.
def test_state_transition_turned_rail_label [] {
    let source = "stateDiagram-v2\n  [*] --> A\n  [*] --> C\n  A --> A: xyz"
    let expected = "┌───┐\n│ ● │\n└───┘\n  ├──────┐\n  ▼      ▼\n┌───┐  ┌───┐\n│ A │◀┐│ C │─┐\n└───┘ │└───┘ │\n      └──xyz─┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A rail into its own source lands its arrowhead on the row its label would take,
# in the cell past the source's border. The head keeps that cell and the text
# starts past it, cut to the cells the run leaves: a label as long as the run never
# repaints the arrowhead and never fuses to the border. The cell the rail leaves by
# and the cell it comes back to are one cell, so it carries the arms of both and
# the descent below it stays joined to the run.
def test_state_transition_self_rail_label_keeps_the_head [] {
    let source = "stateDiagram-v2\n  A --> A: abcd\n  A --> Bravo"
    let expected = "┌───┐\n│ A │◀ab…─┤\n└───┘     │\n  │\n  ▼\n┌───────┐\n│ Bravo │\n└───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `[*]` is a state diagram's own syntax: a plain `graph` carrying it is unaccepted,
# and one unaccepted line prints the whole block as it arrived.
def test_graph_pseudo_state_falls_back [] {
    let source = "graph TD\n  [*] --> A"
    let expected = "mermaid: unrendered — source follows\ngraph TD\n  [*] --> A"
    assert equal (render $source 80) $expected
}

# A composite state draws its members inside a wall box the enclosing flow sizes,
# and its own `[*]` markers with it: the `●` and `◉` glyphs ride inside the wall,
# and the transitions that cross the boundary anchor at the wall — the pseudo-state
# outside is never the one a member declares.
def test_state_composite_renders [] {
    let source = "stateDiagram-v2\n  [*] --> C\n  state C {\n    [*] --> A\n    A --> [*]\n  }\n  C --> B"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌─ C ───┐\n│ ┌───┐ │\n│ │ ● │ │\n│ └───┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ A │ │\n│ └───┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ ◉ │ │\n│ └───┘ │\n└───────┘\n    │\n    ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A member's transitions draw inside the wall, a colon label riding the standing
# label machinery beside the inner arrowhead. An edge that names a member from
# outside the wall anchors at that member's composite instead: first declaration
# owns the member, so the outer mention is a boundary edge.
def test_state_composite_membership [] {
    let source = "stateDiagram-v2\n  state C {\n    A\n    B\n    A --> B: fire\n  }\n  X --> A\n  C --> Y"
    let expected = "┌───┐\n│ X │\n└───┘\n  │\n  ▼\n┌─ C ──────┐\n│ ┌───┐    │\n│ │ A │    │\n│ └───┘    │\n│   │      │\n│   ▼ fire │\n│ ┌───┐    │\n│ │ B │    │\n│ └───┘    │\n└──────────┘\n    │\n    ▼\n┌───┐\n│ Y │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Composites nest to any depth: each level draws at the budget the level above
# leaves it, so at width 24 the long member label is cut with `…` and every line
# still fits. The same block at width 48 keeps its labels whole and fits too.
def test_state_composite_nested [] {
    let source = "stateDiagram-v2\n  state C {\n    [*] --> A\n    state D {\n      AVeryLongStateName --> Z\n    }\n  }"
    let expected = "┌─ C ────────────────┐\n│ ┌───┐  ┌─ D ─────┐ │\n│ │ ● │  │ ┌─────┐ │ │\n│ └───┘  │ │ AV… │ │ │\n│   │    │ └─────┘ │ │\n│   │    │    │    │ │\n│   │    │    ▼    │ │\n│   │    │ ┌───┐   │ │\n│   │    │ │ Z │   │ │\n│   │    │ └───┘   │ │\n│   │    └─────────┘ │\n│   │                │\n│   ▼                │\n│ ┌───┐              │\n│ │ A │              │\n│ └───┘              │\n└────────────────────┘"
    let narrow = (render $source 24)
    assert equal $narrow $expected
    assert_card_fits $narrow 24
    let wide = (render $source 48)
    assert str contains $wide "AVeryLongStateName"
    assert_card_fits $wide 48
}

# The state grammar's rejections keep the family's discipline, at the root and
# inside a composite: a dangling `}`, an unclosed composite, either note form, a
# stereotype, and the `--` concurrency separator each print the block as it
# arrived.
def test_state_composite_unsupported_falls_back [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "stateDiagram-v2\n  A --> B\n  }"
        "stateDiagram-v2\n  state C {\n    A --> B"
        "stateDiagram-v2\n  state C {\n    note right of C\n      text\n    end note\n  }"
        "stateDiagram-v2\n  state C {\n    note left of A : text\n  }"
        "stateDiagram-v2\n  state C {\n    state F <<fork>>\n  }"
        "stateDiagram-v2\n  state C {\n    A\n    --\n    B\n  }"
        "stateDiagram-v2\n  A --> B\n  note right of A : text"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
}
