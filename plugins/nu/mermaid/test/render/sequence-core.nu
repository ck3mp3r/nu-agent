# The sequence family's participant, message, spacing and fallback cases: the
# picture a block of participants and messages draws at the widths the lane ladder
# walks. It is sourced into `test/render.nu` after the plugin itself, so every case
# here sees the same renderer and the same helpers. Run the suite from its entry
# file: `nu plugins/nu/mermaid/test/render.nu`.

# A sequence block lays its participants out as boxed headers, hangs a lifeline
# under each one, and draws one labelled arrow row per message.
def test_sequence_participants_and_messages [] {
    let source = "sequenceDiagram\n  participant A as Alice\n  participant B as Bob\n  A->>B: hi"
    let expected = "┌─Alice─┐    ┌─Bob─┐\n    │    hi     │\n    │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `%%` line is a comment, not a message: the statement splitter drops it, so the
# messages around it draw as if it were absent.
def test_sequence_comment_renders [] {
    let source = "sequenceDiagram\n  %% hi\n  A->>B: x"
    let expected = "┌─A─┐       ┌─B─┐\n  │     x     │\n  │──────────▶│"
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

# A note over one lane, or over a pair, draws as a boxed row above the next
# message row: its walls span those lanes' boxes and its text sits centred
# between them.
def test_sequence_note_renders [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  note over A,B: hi\n  A->>B: go"
    let expected = "┌─A─┐       ┌─B─┐\n┌───── hi ──────┐\n  │    go     │\n  │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let single = "sequenceDiagram\n  note over A: x\n  A->>B: hi"
    let one_lane = "┌─A─┐       ┌─B─┐\n┌ x ┐         │\n  │    hi     │\n  │──────────▶│"
    assert equal (render $single 80) $one_lane
}

# A note beside a lane draws its own box on that side of the lane's box, one row
# per note in source order.
def test_sequence_note_left_right [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  note left of B: left\n  note right of A: right\n  A->>B: go"
    let expected = "┌─A─┐       ┌─B─┐\n  │ ┌ left ┐  │\n  │  ┌ right ┐│\n  │    go     │\n  │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An `actor` line is a participant whose box label carries the one-cell `☺` face,
# with or without an alias.
def test_sequence_actor_prefix [] {
    let source = "sequenceDiagram\n  actor A\n  participant B as Bob\n  A->>B: hi"
    let expected = "┌─☺ A─┐     ┌─Bob─┐\n   │    hi     │\n   │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let aliased = "sequenceDiagram\n  actor A as Alice\n  actor B\n  A->>B: hi"
    let wide = "┌─☺ Alice─┐   ┌─☺ B─┐\n     │    hi     │\n     │──────────▶│"
    assert equal (render $aliased 80) $wide
}

# `autonumber` prefixes every message after it with its running number.
def test_sequence_autonumber_prefixes [] {
    let source = "sequenceDiagram\n  autonumber\n  A->>B: go\n  B-->>A: back"
    let expected = "┌─A─┐       ┌─B─┐\n  │   1. go   │\n  │──────────▶│\n  │  2. back  │\n  │◀─ ─ ─ ─ ─ │"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The note forms this family does not take still reject the block: a bare
# `note : text` (the state grammar's description line), `autonumber` with its
# start or step arguments, and a note with no text.
def test_sequence_note_forms_unsupported_fall_back [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "sequenceDiagram\n  A->>B: hi\n  note : text"
        "sequenceDiagram\n  autonumber 10\n  A->>B: hi"
        "sequenceDiagram\n  note over A\n  A->>B: hi"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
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

# The standalone `activate <id>` and `deactivate <id>` statements open and close the
# same bar the message suffixes open and close: the bar starts on the activate row
# and ends on the deactivate row, one cell beside the lane's lifeline, and each
# statement keeps its own row.
def test_sequence_standalone_activate_deactivate [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  A->>B: go\n  activate B\n  B->>A: back\n  deactivate B"
    let expected = "┌─A─┐       ┌─B─┐\n  │    go     │\n  │──────────▶│\n  │           │┐\n  │   back    ││\n  │◀──────────││\n  │           │┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A standalone activation stands inside the frames it is written in: the bar keeps
# its column and the frame walls keep theirs on the statements' own rows.
def test_sequence_standalone_activate_inside_a_frame [] {
    let source = "sequenceDiagram\n  alt ok\n  A->>B: go\n  activate B\n  B->>A: back\n  deactivate B\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n┌─ alt: ok ───────┐\n│  │    go     │  │\n│  │──────────▶│  │\n│  │           │┐ │\n│  │   back    ││ │\n│  │◀──────────││ │\n│  │           │┘ │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An `activate` no later `deactivate` closes rejects the block, the way an unpaired
# `+` suffix does: the bar would never close.
def test_sequence_standalone_activate_nounpair_rejects [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "sequenceDiagram\n  participant A\n  participant B\n  A->>B: go\n  activate B"
        "sequenceDiagram\n  participant A\n  activate B\n  deactivate C"
        "sequenceDiagram\n  activate B\n  deactivate B\n  deactivate B"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
}

# A lane holds one bar at a time, so a second `activate` of a lane already active
# rejects even when the block closes every bar it opened.
def test_sequence_standalone_double_activate_rejects [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "sequenceDiagram\n  participant A\n  participant B\n  activate B\n  activate B\n  deactivate B"
        "sequenceDiagram\n  participant A\n  participant B\n  activate B\n  activate B"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
}
