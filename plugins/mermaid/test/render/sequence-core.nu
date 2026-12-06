# The sequence family's participant, message, spacing and fallback cases: the
# picture a block of participants and messages draws at the widths the lane ladder
# walks. It is sourced into `test/render.nu` after the plugin itself, so every case
# here sees the same renderer and the same helpers. Run the suite from its entry
# file: `nu plugins/mermaid/test/render.nu`.

# A sequence block lays its participants out as boxed headers, hangs a lifeline
# under each one, and draws one labelled arrow row per message.
def test_sequence_participants_and_messages [] {
    let source = "sequenceDiagram\n  participant A as Alice\n  participant B as Bob\n  A->>B: hi"
    let expected = "┌─Alice─┐    ┌─Bob─┐\n    │    hi     │\n    │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The reply reads backwards: its arrowhead sits beside the sender's lifeline, and
# the dashed shaft spaces its dashes so the last cell before the head is one.
def test_sequence_dashed_reply [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  A->>B: ping\n  B-->>A: pong"
    let expected = "┌─A─┐       ┌─B─┐\n  │   ping    │\n  │──────────▶│\n  │   pong    │\n  │◀─ ─ ─ ─ ─ │"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The plain arrow forms carry a plain head; only the doubled head gets `◀`/`▶`,
# and the doubled shaft is the one that draws dashes.
def test_sequence_plain_and_dashed_arrows [] {
    let source = "sequenceDiagram\n  A->B: plain\n  B-->A: dashed"
    let expected = "┌─A─┐       ┌─B─┐\n  │   plain   │\n  │──────────>│\n  │  dashed   │\n  │<─ ─ ─ ─ ─ │"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The first message's sender sits leftmost even when the block declared another
# participant first, so the first arrow is never drawn backwards.
def test_sequence_first_message_leads [] {
    let source = "sequenceDiagram\n  participant A as Alice\n  participant B as Bob\n  B->>A: hello"
    let expected = "┌─Bob─┐    ┌─Alice─┐\n   │   hello   │\n   │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A message into its own lane draws a loop beside the lifeline, its text on the
# same row.
def test_sequence_self_message [] {
    let source = "sequenceDiagram\n  participant A as Alice\n  A->>A: retry"
    let expected = "┌─Alice─┐\n    │└─▶ retry"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A card too narrow for the comfortable pitch spends the spacing first: the boxes
# keep one cell between them and every label survives whole.
def test_sequence_compact_spacing [] {
    let source = "sequenceDiagram\n  participant A as Alpha\n  participant B as Bravo\n  A->>B: hi"
    let expected = "┌─Alpha─┐ ┌─Bravo─┐\n    │   hi    │\n    │────────▶│"
    let card = (render $source 20)
    assert equal $card $expected
    assert_card_fits $card 20
}

# Only a card that even the compact lanes cannot fit cuts its labels, and the cut
# says so with `…`.
def test_sequence_alias_truncation [] {
    let source = "sequenceDiagram\n  participant A as DeploymentPipeline\n  participant B as Bravo\n  A->>B: go"
    let expected = "┌─De…─┐ ┌─Br…─┐\n   │  go   │\n   │──────▶│"
    let card = (render $source 16)
    assert equal $card $expected
    assert_card_fits $card 16
}

# A message longer than the cells between its two lanes is cut to that gap, so it
# never covers a lifeline.
def test_sequence_message_text_truncation [] {
    let source = "sequenceDiagram\n  A->>B: a very long message"
    let expected = "┌─A─┐       ┌─B─┐\n  │a very lon…│\n  │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A note is syntax this renderer does not draw, so the whole block prints as it
# arrived rather than as a picture that silently dropped the note.
def test_sequence_note_falls_back [] {
    let source = "sequenceDiagram\n  participant A\n  Note over A: x"
    let expected = "mermaid: unrendered — source follows\nsequenceDiagram\n  participant A\n  Note over A: x"
    assert equal (render $source 80) $expected
}

# An `alt` frame is the same: one line outside the accepted syntax rejects the
# whole family.
def test_sequence_alt_frame_falls_back [] {
    let source = "sequenceDiagram\n  A->>B: x\n  alt yes"
    let expected = "mermaid: unrendered — source follows\nsequenceDiagram\n  A->>B: x\n  alt yes"
    assert equal (render $source 80) $expected
}

# An activation suffix names no participant, so the message that carries one is
# rejected rather than drawn against a participant called `+B`.
def test_sequence_activation_suffix_falls_back [] {
    let source = "sequenceDiagram\n  A->>+B: x"
    let expected = "mermaid: unrendered — source follows\nsequenceDiagram\n  A->>+B: x"
    assert equal (render $source 80) $expected
}

# The family keyword has a second name, and both draw the same picture.
def test_sequence_keyword_arm [] {
    let expected = "┌─A─┐       ┌─B─┐\n  │    hi     │\n  │──────────▶│"
    let full = (render "sequenceDiagram\n  A->>B: hi" 80)
    assert equal $full $expected
    assert_card_fits $full 80
    let short = (render "sequence\n  A->>B: hi" 80)
    assert equal $short $expected
    assert_card_fits $short 80
}

# A block that declares participants and no messages still hangs their lifelines
# below the boxes.
def test_sequence_declarations_only [] {
    let source = "sequenceDiagram\n  participant A as Alice\n  participant B as Bob"
    let expected = "┌─Alice─┐    ┌─Bob─┐\n    │           │"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
