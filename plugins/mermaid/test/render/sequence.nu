# The sequence family's narrow-width cases: the lane ladder's two-cell floor and
# the dashed shaft sent rightward. It is sourced into `test/render.nu` after the
# plugin itself, so every case here sees the same renderer and the same helpers.
# Run the suite from its entry file: `nu plugins/mermaid/test/render.nu`.

# Four lanes at their two-cell cut: the shared label budget stops there, so the
# lane set stands wider than the card. The case pins that floor.
def test_sequence_four_lane_label_floor [] {
    let source = "sequenceDiagram\n  participant A as Alpha\n  participant B as Bravo\n  participant C as Charlie\n  participant D as Delta\n  A->>B: hi\n  C->>D: hi"
    let expected = "┌─A…─┐ ┌─B…─┐ ┌─C…─┐ ┌─D…─┐\n  │  hi  │      │      │\n  │─────▶│      │      │\n  │      │      │  hi  │\n  │      │      │─────▶│"
    assert equal (render $source 20) $expected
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
