# The flowchart family's pointed-shape cases: a hexagon `a{{text}}` slants all four
# corners outward, a parallelogram `a[/text/]` leans right or `a[\text\]` left, a
# trapezoid `a[/text\]` slants its top corners and `a[\text/]` its bottom ones, and
# an asymmetric `a>text]` stands a point in its right border. Every shape stays
# three rows tall, and as wide as its label plus the cells it spends: the point
# costs the asymmetric box two cells more than a square's. It is sourced into
# `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A hexagon slants its top corners apart and its bottom corners together, so the
# node reads as a pointed box rather than a square.
def test_flowchart_shapes_pointed_hexagon_tb [] {
    let source = "flowchart TB\n  H{{Pick}}"
    let expected = "╱──────╲\n│ Pick │\n╲──────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A parallelogram leans right: both its left corners slant the same way, which is
# what tells it apart from the hexagon's opposing pair.
def test_flowchart_shapes_pointed_parallelogram_tb [] {
    let source = "flowchart TB\n  P[/Load/]"
    let expected = "╱──────╱\n│ Load │\n╱──────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The mirrored bracket leans left, so every corner slants the other way.
def test_flowchart_shapes_pointed_parallelogram_back_tb [] {
    let source = "flowchart TB\n  N[\\Trim\\]"
    let expected = "╲──────╲\n│ Trim │\n╲──────╲"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A trapezoid slants its top corners and keeps a flat bottom, so the two halves of
# the box read as different widths.
def test_flowchart_shapes_pointed_trapezoid_tb [] {
    let source = "flowchart TB\n  M[/Sort\\]"
    let expected = "╱──────╲\n│ Sort │\n╰──────╯"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The other trapezoid slants its bottom corners under a flat top, the pair of the
# case above read from the other end.
def test_flowchart_shapes_pointed_trapezoid_back_tb [] {
    let source = "flowchart TB\n  T[\\Wait/]"
    let expected = "╭──────╮\n│ Wait │\n╲──────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An asymmetric box carries the point its bracket names in the border one cell
# inside the right wall, and spends two cells more than a square so the label
# keeps a cell of its own either side.
def test_flowchart_shapes_pointed_asym_tb [] {
    let source = "flowchart TB\n  A>Flag]"
    let expected = "┌────────┐\n│ Flag ▶ │\n└────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A pointed node lays out in the horizontal direction as any other box does.
def test_flowchart_shapes_pointed_hexagon_lr [] {
    let source = "flowchart LR\n  H{{Pick}}"
    let expected = "╱──────╲\n│ Pick │\n╲──────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A square, a hexagon and a parallelogram stand in one row: each keeps its own
# corner family, and the square's card is unchanged by the shapes beside it.
def test_flowchart_shapes_pointed_mix_lr [] {
    let source = "flowchart LR\n  A[Sq] --> H{{Pick}}\n  H --> P[/Load/]"
    let expected = "┌────┐  ╱──────╲  ╱──────╱\n│ Sq │─▶│ Pick │─▶│ Load │\n└────┘  ╲──────╱  ╱──────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Right to left mirrors the block: the point glyph turns to `◀` and lands one cell
# inside the left wall, where the box's own mirror puts it.
def test_flowchart_shapes_pointed_asym_rl [] {
    let source = "flowchart RL\n  A>Flag] --> B[End]"
    let expected = "┌─────┐  ┌────────┐\n│ End │◀─│ ◀ Flag │\n└─────┘  └────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Bottom to top turns every slant over: a right-leaning parallelogram reads left
# leaning from below, because its own corners mirror with the rest of the card.
def test_flowchart_shapes_pointed_parallelogram_bt [] {
    let source = "flowchart BT\n  P[/Load/]"
    let expected = "╲──────╲\n│ Load │\n╲──────╲"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
