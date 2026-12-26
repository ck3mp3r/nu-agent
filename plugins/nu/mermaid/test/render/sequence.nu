# The sequence family's narrow-width cases: the lane ladder's tight rung, the clip
# below it, and the dashed shaft sent rightward. It is sourced into `test/render.nu`
# after the plugin itself, so every case here sees the same renderer and the same
# helpers. Run the suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# Four lanes at their two-cell cut stand wider than a twenty-cell card, so the
# ladder spends the padding and the labels too: every box is one character in one
# cell, the lane set is fifteen cells, and the card holds it whole. The case pins
# that the two-cell cut is no longer a wall the ladder stops at.
def test_sequence_four_lane_tight_rung_fits [] {
    let source = "sequenceDiagram\n  participant A as Alpha\n  participant B as Bravo\n  participant C as Charlie\n  participant D as Delta\n  A->>B: hi\n  C->>D: hi"
    let expected = "┌A┐ ┌B┐ ┌C┐ ┌D┐\n │hi │   │   │\n │──▶│   │   │\n │   │   │hi │\n │   │   │──▶│"
    let card = (render $source 20)
    assert equal $card $expected
    assert_card_fits $card 20
}

# A dashed message sent rightward staggers its dashes the way the reply does, so
# the last cell before the head is one.
def test_sequence_dashed_rightward [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  A-->>B: pong"
    let expected = "┌─A─┐       ┌─B─┐\n  │   pong    │\n  │ ─ ─ ─ ─ ─▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A two-lane block below the compact floor draws on the tight rung: each box keeps
# one cell either side of a one-character label, so the whole card is seven cells
# and an eight-cell width holds it whole.
def test_sequence_two_lane_narrow_fits [] {
    let source = "sequenceDiagram\n  participant p1\n  participant p2\n  p1->>p2: t"
    let expected = "┌p┐ ┌p┐\n │ t │\n │──▶│"
    let card = (render $source 8)
    assert equal $card $expected
    assert_card_fits $card 8
}

# Seven cells is the tight rung's floor for two lanes: a card exactly that wide
# draws every box whole, and one cell narrower takes the clip instead, cutting the
# second box's right border rather than spilling past the card.
def test_sequence_bare_floor_boundary [] {
    let source = "sequenceDiagram\n  participant A as Alice\n  participant B as Bob\n  A->>B: hi"
    let expected = "┌A┐ ┌B┐\n │hi │\n │──▶│"
    let card = (render $source 7)
    assert equal $card $expected
    assert_card_fits $card 7
    assert equal ((render $source 6 | lines | first)) "┌A┐ ┌B"
}

# Three lanes need eleven cells on the tight rung, so an eight-cell width takes the
# last rung: every line is cut to the width, and the boxes past it fall away
# rather than spilling past the card.
def test_sequence_three_lane_clips [] {
    let source = "sequenceDiagram\n  participant p1\n  participant p2\n  participant p3\n  p1->>p2: t"
    let card = (render $source 8)
    assert_card_fits $card 8
    assert equal (($card | lines | first)) "┌p┐ ┌p┐"
}
