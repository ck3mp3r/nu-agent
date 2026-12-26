# The sequence family's lifeline cases: the activation bar a message suffix opens and
# closes, the `✕` a `destroy` line draws where a lifeline stops, and the box a
# `create` line moves down to the first row that names its participant. It is
# sourced into `test/render.nu` after the plugin itself, so every case here sees the
# same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# `A->>+B` activates the message's target and `B-->>-A` deactivates the sender, so the
# lane draws a bar in the column beside its lifeline: `┐` on the row the activating
# arrow lands, `│` across the span, and `┘` on the row the deactivating message
# stands. The lifeline and every message row keep drawing inside the span.
def test_sequence_activation_bar_renders [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  A->>+B: go\n  A->>B: more\n  B-->>-A: done"
    let expected = "┌─A─┐       ┌─B─┐\n  │    go     │\n  │──────────▶│┐\n  │   more    ││\n  │──────────▶││\n  │   done    │┘\n  │◀─ ─ ─ ─ ─ │"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A span one row deep — a self-activation closed on the next row — draws both caps in
# one cell and stops: the walk between the caps does not run, so nothing is written
# under the bottom cap.
def test_sequence_activation_one_row_span [] {
    let source = "sequenceDiagram\n  A->>+A: x\n  A-->>-A: y"
    let expected = "┌─A─┐\n  │└─▶ x\n  │└─▶ y"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same one-row span closing into a second lane leaves the closing message's shaft
# row clean: the bar stops at its bottom cap, and the shaft starts one cell past the
# bar column.
def test_sequence_activation_one_row_close_lands_clean [] {
    let source = "sequenceDiagram\n  A->>+A: x\n  A-->>-B: y"
    let expected = "┌─A─┐       ┌─B─┐\n  │└─▶ x      │\n  │┘    y     │\n  │ ─ ─ ─ ─ ─▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A frame's walls are their own cells, so an activation inside one rides in the lane
# it belongs to: the bar stands one column beside the lifeline and the frames keep
# the columns they reserve.
def test_sequence_activation_inside_a_frame [] {
    let source = "sequenceDiagram\n  alt ok\n  A->>+B: go\n  B-->>-A: done\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n┌─ alt: ok ───────┐\n│  │    go     │  │\n│  │──────────▶│┐ │\n│  │   done    │┘ │\n│  │◀─ ─ ─ ─ ─ │  │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `destroy B` ends B's lifeline on its own row with `✕`, and every row below draws
# nothing in B's column while the other lanes keep drawing.
def test_sequence_destroy_stops_lifeline [] {
    let source = "sequenceDiagram\n  participant A\n  participant B\n  participant C\n  A->>B: hi\n  destroy B\n  A->>C: after"
    let expected = "┌─A─┐       ┌─B─┐       ┌─C─┐\n  │    hi     │           │\n  │──────────▶│           │\n  │           ✕           │\n  │         after         │\n  │──────────────────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `create B` moves B's box down to the row of the message that first names it, so row
# 0 carries no box for B, its lifeline starts under that box, and the message text
# keeps one blank cell clear of the box.
def test_sequence_create_box_at_row [] {
    let source = "sequenceDiagram\n  participant A\n  create B\n  A->>B: hi"
    let expected = "┌─A─┐\n  │   hi    ┌─B─┐\n  │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `create` line no message names still draws: the lane's box stands on the create
# statement's own row, and its lifeline runs from the row under that box.
def test_sequence_create_alone_renders [] {
    let source = "sequenceDiagram\n  create W"
    let expected = "\n┌─W─┐\n  │"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `create` row whose lane no message names keeps its box on that row while the
# block's messages draw below it: a created lane is not required to be a message end.
def test_sequence_create_lane_stands_beside_messages [] {
    let source = "sequenceDiagram\n  create B\n  A->>C: x"
    let expected = "┌─A─┐                   ┌─C─┐\n  │         ┌─B─┐         │\n  │           │           │\n  │           x           │\n  │──────────────────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The keyword forms name the same participants the bare form does: `create
# participant <id>` draws a plain box, and `create actor <id>` carries the `☺` face.
def test_sequence_create_participant_keyword [] {
    let source = "sequenceDiagram\n  participant A\n  create participant W\n  A->>W: hi"
    let expected = "┌─A─┐\n  │   hi    ┌─W─┐\n  │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

def test_sequence_create_keyword_actor [] {
    let source = "sequenceDiagram\n  participant A\n  create actor W\n  A->>W: hello"
    let expected = "┌─A─┐\n  │ hello  ┌─☺ W─┐\n  │──────────▶│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `destroy` takes the same keyword, and draws the `✕` the bare form draws.
def test_sequence_destroy_keyword [] {
    let source = "sequenceDiagram\n  participant A\n  participant W\n  A->>W: hi\n  destroy participant W"
    let expected = "┌─A─┐       ┌─W─┐\n  │    hi     │\n  │──────────▶│\n  │           ✕"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Every activation this renderer cannot pair rejects the block, so it prints the
# source instead of a bar that never closes: a `+` with no `-`, a `-` with none open,
# nested activations on one lane, a `create` of a name the diagram already declares,
# a message that names a destroyed lane from either side, and a second `destroy` of
# the same lane.
def test_sequence_activation_unpaired_rejects [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "sequenceDiagram\n  A->>+B: x"
        "sequenceDiagram\n  A->>B: x\n  B-->>-A: y"
        "sequenceDiagram\n  A->>+B: x\n  A->>+B: y\n  B-->>-A: z"
        "sequenceDiagram\n  participant A\n  participant B\n  create B\n  A->>B: hi"
        "sequenceDiagram\n  A->>B: hi\n  destroy B\n  B->>A: bye"
        "sequenceDiagram\n  A->>B: hi\n  destroy B\n  A->>B: bye"
        "sequenceDiagram\n  A->>B: hi\n  destroy B\n  destroy B"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
}

# A created participant whose first message goes into its own lane draws its box and
# the loop side by side: the hook starts one blank cell past the box instead of
# through it.
def test_sequence_create_self_message_keeps_the_box [] {
    let source = "sequenceDiagram\n  participant A\n  create B\n  B->>B: wait"
    let expected = "            ┌─A─┐\n┌─B─┐ └─▶ wait│"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
