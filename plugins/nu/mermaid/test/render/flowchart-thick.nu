# The flowchart family's thick-link cases: a `==>`, `===`, `== text ==>` or
# `==>|text|` statement draws its run with the double-line box-drawing glyphs, and
# the joint it leaves through its source's border takes the double form too. A
# cell a thick edge shares with a solid or a dashed one resolves to the thick
# family, and the run cells a wide gutter gives that edge resolve the same way
# whichever order the two statements take. The arrowheads stay the single-line
# glyphs the family draws everywhere else. It is
# sourced into `test/render.nu` after the plugin itself, so every case here sees
# the same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A thick arrow is the only edge of a top-to-bottom block: its run reads `║`, and
# the joint carved in its source's bottom border reads `╦`, so the double line
# joins a single-line box wall. The arrowhead stays `▼`.
def test_flowchart_thick_tb [] {
    let source = "flowchart TB\n  A ==> B"
    let expected = "┌───┐\n│ A │\n└─╦─┘\n  ║\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same edge read left to right: the run between the two columns reads `═`,
# and the arrowhead the gutter carries stays `▶`.
def test_flowchart_thick_lr [] {
    let source = "flowchart LR\n  A ==> B"
    let expected = "┌───┐  ┌───┐\n│ A │═▶│ B │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The open thick link carries no head: the run reaches the target's wall as `║` in
# every run row, the same ruling the thin `---` separator follows.
def test_flowchart_thick_open_tb [] {
    let source = "flowchart TB\n  A === B"
    let expected = "┌───┐\n│ A │\n└─╦─┘\n  ║\n  ║\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The open thick link read left to right: the gutter carries `═` alone, with no
# arrowhead beside it.
def test_flowchart_thick_open_lr [] {
    let source = "flowchart LR\n  A === B"
    let expected = "┌───┐  ┌───┐\n│ A │══│ B │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An arrowed and an open thick statement in one block each draw their own ruling:
# the `==>` edge keeps its head and the `===` edge runs headless to its wall.
def test_flowchart_thick_open_and_arrowed_in_one_block [] {
    let source = "flowchart TB\n  A ==> B\n  A === C"
    let expected = "┌───┐\n│ A │\n└─╦─┘\n  ╠══════╗\n  ▼      ║\n┌───┐  ┌───┐\n│ B │  │ C │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A thick edge may carry its text between the two separators of its statement. The
# text stands beside the arrowhead the way a solid edge's label does, and the run
# into the head stays thick.
def test_flowchart_thick_label_tb [] {
    let source = "flowchart TB\n  A == hop ==> B"
    let expected = "┌───┐\n│ A │\n└─╦─┘\n  ║\n  ▼ hop\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The pipe form carries its text the same way, in the gutter above the run it
# crosses: the run reads `═` and the head `▶`.
def test_flowchart_thick_pipe_lr [] {
    let source = "flowchart LR\n  A ==>|hop| B"
    let expected = "┌───┐ hop ┌───┐\n│ A │════▶│ B │\n└───┘     └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A cell two edges share resolves to the thick family: the solid edge arms the
# gutter cell and the thick one arms it too, so the run reads `═` and neither
# edge reads as the one laid over the other.
def test_flowchart_thick_shares_the_cell [] {
    let source = "flowchart LR\n  A --> B\n  A ==> B"
    let expected = "┌───┐  ┌───┐\n│ A │═▶│ B │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A thick edge that is no layer step leaves its source through a carved joint and
# runs down a channel of its own beside the boxes. The joint, the descent, the run
# along the rail's own row and the corner that ends it are all double-line, so the
# rail reads as one thick line and no box wall gains a double glyph.
def test_flowchart_thick_rail_tb [] {
    let source = "graph TB\n  A ==> B\n  B ==> C\n  C ==> A"
    let expected = "┌───┐\n│ A │◀╗\n└─╦─┘ ║\n  ║   ║\n  ▼   ║\n┌───┐ ║\n│ B │ ║\n└─╦─┘ ║\n  ║   ║\n  ▼   ║\n┌───┐ ║\n│ C │═╝\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A pipe label widens the gutter, so the run between the two columns is a range
# of cells rather than the one the arms hold. The thick statement stated first
# keeps every one of them when the solid edge arrives second: thick outranks
# solid.
def test_flowchart_thick_run_outranks_solid_stated_first [] {
    let source = "flowchart LR\n  A ==>|hop hop hop hop| B\n  A --> B"
    let expected = "┌───┐ hop hop hop hop ┌───┐\n│ A │════════════════▶│ B │\n└───┘                 └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same two statements the other way round: the solid edge paints the run
# cells first and the thick edge that follows must still take them. The card
# reads as its mirror, so neither statement order decides the run's style.
def test_flowchart_thick_run_outranks_solid_stated_second [] {
    let source = "flowchart LR\n  A --> B\n  A ==>|hop hop hop hop| B"
    let expected = "┌───┐ hop hop hop hop ┌───┐\n│ A │════════════════▶│ B │\n└───┘                 └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A dashed run holds the gutter cells until a thick run asks for them: thick
# outranks dashed, and the earlier statement keeps no ink of its own.
def test_flowchart_thick_run_outranks_dashed_stated_first [] {
    let source = "flowchart LR\n  A ==>|hop hop hop hop| B\n  A -.-> B"
    let expected = "┌───┐ hop hop hop hop ┌───┐\n│ A │════════════════▶│ B │\n└───┘                 └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same pair the other way round: a dashed edge stated last never downgrades a
# run cell the double-line family already holds.
def test_flowchart_thick_run_outranks_dashed_stated_second [] {
    let source = "flowchart LR\n  A -.-> B\n  A ==>|hop hop hop hop| B"
    let expected = "┌───┐ hop hop hop hop ┌───┐\n│ A │════════════════▶│ B │\n└───┘                 └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A state diagram has no thick transition, so a thick separator written there
# rejects its whole block: the card carries the source verbatim instead of a
# picture the dialect does not draw.
def test_flowchart_thick_state_stays_rejected [] {
    let source = "stateDiagram-v2\n  A ==> B"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  A ==> B"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
