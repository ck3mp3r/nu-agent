# The flowchart family's dotted-edge cases: a `-.->` statement draws its run with
# the dashed box-drawing glyphs, keeps the solid corners and arrowheads the
# family draws everywhere else, and never touches the glyphs a solid edge owns.
# It is sourced into `test/render.nu` after the plugin itself, so every case here
# sees the same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A dotted edge is the only edge of a top-to-bottom block: its run reads `┆`,
# and the cell its box's border joins keeps the `┬` anchor, so the dashed line
# leaves a whole box.
def test_flowchart_dotted_tb [] {
    let source = "flowchart TB\n  A -.-> B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ┆\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The headless dotted separator: `A -.- B` names a dotted run that carries no end
# form of its own, so the run reads `┆` to the target wall and draws no head.
def test_flowchart_dotted_headless_tb [] {
    let source = "flowchart TB\n  a -.- b"
    let expected = "┌───┐\n│ a │\n└─┬─┘\n  ┆\n  ┆\n┌───┐\n│ b │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The headless dotted separator takes a pipe label after it, the label riding the
# row the run reaches the target on.
def test_flowchart_dotted_headless_pipe_label_tb [] {
    let source = "flowchart TB\n  a -.-|t| b"
    let expected = "┌───┐\n│ a │\n└─┬─┘\n  ┆\n  ┆ t\n┌───┐\n│ b │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same edge read left to right: the run between the two columns reads `┄`,
# and the arrowhead the gutter carries stays `▶`.
def test_flowchart_dotted_lr [] {
    let source = "flowchart LR\n  A -.-> B"
    let expected = "┌───┐  ┌───┐\n│ A │┄▶│ B │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A dotted edge may carry its text between the two dots of its separator. The
# text stands beside the arrowhead the way a solid edge's label does, and the run
# into the head stays dashed.
def test_flowchart_dotted_label [] {
    let source = "flowchart TB\n  A -. hop .-> B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ┆\n  ▼ hop\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A block that mixes a dotted edge with a solid one draws each in its own style:
# the solid run keeps `│` and the dotted run draws `┆` beside it.
def test_flowchart_dotted_mix_solid [] {
    let source = "flowchart TB\n  A -.-> B\n  B --> C"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ┆\n  ▼\n┌───┐\n│ B │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A pipe label widens the gutter, so a dotted edge and a solid one share a run
# cell by cell. Solid outranks dashed there, and the run resolves the same way
# whichever statement stands first.
def test_flowchart_solid_run_outranks_dashed_stated_first [] {
    let source = "flowchart LR\n  A -->|hop hop hop hop| B\n  A -.-> B"
    let expected = "┌───┐ hop hop hop hop ┌───┐\n│ A │────────────────▶│ B │\n└───┘                 └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same pair the other way round: the dotted edge paints the run cells first
# and the solid edge that follows takes them, so no statement order decides the
# run's style.
def test_flowchart_solid_run_outranks_dashed_stated_second [] {
    let source = "flowchart LR\n  A -.-> B\n  A -->|hop hop hop hop| B"
    let expected = "┌───┐ hop hop hop hop ┌───┐\n│ A │────────────────▶│ B │\n└───┘                 └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A dotted edge stated outside the container that owns both of its ends draws
# inside that wall, and the container pass keeps the run dashed: the restatement
# adds no second line, and the card inside the wall reads as the block declared
# it.
def test_flowchart_dotted_subgraph [] {
    let source = "flowchart TB\n  subgraph S\n    A\n    B\n  end\n  A -.-> B"
    let expected = "┌─ S ───┐\n│ ┌───┐ │\n│ │ A │ │\n│ └─┬─┘ │\n│   ┆   │\n│   ▼   │\n│ ┌───┐ │\n│ │ B │ │\n│ └───┘ │\n└───────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
    let inside = (render "flowchart TB\n  subgraph S\n    A -.-> B\n  end" 40)
    assert equal $card $inside
}

# A connector that leaves a container's wall binds to the joint the wall carries:
# the carved `┬` puts its stub on the border's lower edge, so the elbow row's `┘`
# stem meets it and the joint, the elbow and the head read as one line.
def test_flowchart_subgraph_exit_binds_the_joint [] {
    let source = "flowchart TB\n  subgraph S\n    A -. hop .-> B\n  end\n  S --> C"
    let expected = "┌─ S ─────┐\n│ ┌───┐   │\n│ │ A │   │\n│ └─┬─┘   │\n│   ┆     │\n│   ▼ hop │\n│ ┌───┐   │\n│ │ B │   │\n│ └───┘   │\n└────┬────┘\n  ┌──┘\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A dotted edge that is no layer step leaves its source on a rail below the boxes.
# The joint the rail departs through sits on the source's bottom border and carries
# the down arm, so `┬` puts its stub on the border's lower edge where the dashed
# descender's ink starts: the joint stays solid and the run below it stays `┆`.
def test_flowchart_lr_dashed_rail_binds_the_joint [] {
    let source = "flowchart LR\n  A --> B\n  B -.-> C\n  C -. verify .-> A"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ A │─▶│ B │┄▶│ C │\n└───┘  └───┘  └─┬─┘\n  ▲             ┆\n  └┄verify┄┄┄┄┄┄┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A state diagram has no dotted transition, so a separator written there rejects
# its whole block: the card carries the source verbatim instead of a picture the
# dialect does not draw.
def test_state_dotted_stays_rejected [] {
    let source = "stateDiagram-v2\n  A -.-> B"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  A -.-> B"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
