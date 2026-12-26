# The flowchart family's round-shape cases: a stadium `a([text])` draws curved top
# and bottom corners, a cylinder `a[(text)]` draws a curved top over a flat bottom,
# and a subroutine `a[[text]]` keeps the square wall with a bar inside each side and
# the junctions those bars leave in the borders. Every shape stays three rows tall
# and as wide as its label plus the cells it spends, in each direction. It is
# sourced into `test/render.nu` after the plugin itself, so every case here sees
# the same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A stadium box curves all four corners: the top reads `╭──╮` and the bottom
# `╰──╯`, so the node reads as a pill rather than a square.
def test_flowchart_shapes_round_stadium_tb [] {
    let source = "flowchart TB\n  S([Go])"
    let expected = "╭────╮\n│ Go │\n╰────╯"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A cylinder curves its top only: the bottom stays the flat `└──┘` run, which is
# what tells it apart from the stadium's matching curves.
def test_flowchart_shapes_round_cylinder_tb [] {
    let source = "flowchart TB\n  D[(Save)]"
    let expected = "╭──────╮\n│ Save │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Bottom to top turns the cylinder over: the curved edge moves to the bottom and
# the flat run sits on top, so the card is the top-to-bottom pin flipped.
def test_flowchart_shapes_round_cylinder_bt [] {
    let source = "flowchart BT\n  D[(Save)]"
    let expected = "┌──────┐\n│ Save │\n╰──────╯"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A subroutine stands its label between two bars, one cell inside each wall, and
# each bar joins its border: `┬` in the top run and `┴` in the bottom one. The box
# is two cells wider than a square's for the same label.
def test_flowchart_shapes_round_subroutine_tb [] {
    let source = "flowchart TB\n  R[[Fetch]]"
    let expected = "┌┬───────┬┐\n││ Fetch ││\n└┴───────┴┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Left to right draws the subroutine with no edge attached: the box is symmetric,
# so the card matches the top-to-bottom pin, and the pin guards that the direction
# path never turns the bars or moves their junctions.
def test_flowchart_shapes_round_subroutine_lr [] {
    let source = "flowchart LR\n  R[[Fetch]]"
    let expected = "┌┬───────┬┐\n││ Fetch ││\n└┴───────┴┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A shaped node stands at both ends of one edge: the stadium's own width places
# the joint the edge leaves through, the subroutine's wider box places the
# arrowhead, and the elbow between them joins the two columns.
def test_flowchart_shapes_round_ends_tb [] {
    let source = "flowchart TB\n  S([Go]) --> R[[Fetch]]"
    let expected = "╭────╮\n│ Go │\n╰─┬──╯\n  └──┐\n     ▼\n┌┬───────┬┐\n││ Fetch ││\n└┴───────┴┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A square, a stadium and a cylinder stand in one row: each keeps its own glyph
# family, and the square's card is unchanged by the shapes beside it.
def test_flowchart_shapes_round_mix_lr [] {
    let source = "flowchart LR\n  A[Sq] --> S([Go])\n  S --> C[(Save)]"
    let expected = "┌────┐  ╭────╮  ╭──────╮\n│ Sq │─▶│ Go │─▶│ Save │\n└────┘  ╰────╯  └──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Right to left mirrors the same block: the first layer sits on the right, and
# every curved corner lands in the cell its mirror gives it.
def test_flowchart_shapes_round_mix_rl [] {
    let source = "flowchart RL\n  A[Sq] --> S([Go])\n  S --> C[(Save)]"
    let expected = "╭──────╮  ╭────╮  ┌────┐\n│ Save │◀─│ Go │◀─│ Sq │\n└──────┘  ╰────╯  └────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Bottom to top mirrors the two-node card from below: every curved corner, every
# bar junction and both border glyphs turn over, so the stadium's joint reads
# `┴` where the top-to-bottom card draws `┬`.
def test_flowchart_shapes_round_chain_bt [] {
    let source = "flowchart BT\n  S([Go]) --> R[[Fetch]]"
    let expected = "┌┬───────┬┐\n││ Fetch ││\n└┴───────┴┘\n     ▲\n  ┌──┘\n╭─┴──╮\n│ Go │\n╰────╯"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
