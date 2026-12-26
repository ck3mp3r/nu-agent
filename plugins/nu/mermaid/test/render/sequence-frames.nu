# The sequence family's frame cases: the six kinds a block may open (`alt`, `opt`,
# `loop`, `par`, `break`, `rect`), the branch dividers `else` and `and` draw, and the
# walls a nested frame stands inside its enclosing one. It is sourced into
# `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# An `alt` frame draws its walls around the rows its members claim, and each `else`
# branch draws a divider row labelled with that branch's text.
def test_sequence_alt_else_frame [] {
    let source = "sequenceDiagram\n  A->>B: one\n  alt ok\n  A->>B: two\n  else no\n  B-->>A: three\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n   │    one    │\n   │──────────▶│\n┌─ alt: ok ───────┐\n│  │    two    │  │\n│  │──────────▶│  │\n├─ else: no ──────┤\n│  │   three   │  │\n│  │◀─ ─ ─ ─ ─ │  │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An `opt` frame carries its keyword and its text on the top wall, and its members
# draw inside the walls.
def test_sequence_opt_frame [] {
    let source = "sequenceDiagram\n  A->>B: go\n  opt maybe\n  B-->>A: yes\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n   │    go     │\n   │──────────▶│\n┌─ opt: maybe ────┐\n│  │    yes    │  │\n│  │◀─ ─ ─ ─ ─ │  │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `rect` nested inside a `loop` stands its walls one column inside the enclosing
# frame's, and the colour argument `rect` writes is read and dropped: the wall is
# blank.
def test_sequence_loop_frame_nests_rect [] {
    let source = "sequenceDiagram\n  loop retry\n  A->>B: a\n  rect rgba(0,0,0,0.5)\n  A->>B: b\n  end\n  end"
    let expected = "  ┌─A─┐       ┌─B─┐\n┌─ loop: retry ─────┐\n│   │     a     │   │\n│   │──────────▶│   │\n│┌─────────────────┐│\n││  │     b     │  ││\n││  │──────────▶│  ││\n│└─────────────────┘│\n└───────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `par` frame draws one divider row per `and` branch, labelled with the branch
# text; a `par` written with no text names itself on the top wall.
def test_sequence_par_and_frame [] {
    let source = "sequenceDiagram\n  par\n  A->>B: x\n  and other\n  B-->>A: y\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n┌─ par ───────────┐\n│  │     x     │  │\n│  │──────────▶│  │\n├─ and: other ────┤\n│  │     y     │  │\n│  │◀─ ─ ─ ─ ─ │  │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `break` frame is a labelled frame like the others: the keyword and its text
# ride the top wall, and the member rows draw inside.
def test_sequence_break_frame [] {
    let source = "sequenceDiagram\n  A->>B: z\n  break fail\n  B-->>A: nope\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n   │     z     │\n   │──────────▶│\n┌─ break: fail ───┐\n│  │   nope    │  │\n│  │◀─ ─ ─ ─ ─ │  │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Three frames nested each stand one column inside the one around them, so the
# outermost walls hold the two columns a depth-two and a depth-three frame need.
def test_sequence_frame_nesting_depth [] {
    let source = "sequenceDiagram\n  alt a\n  opt b\n  loop c\n  A->>B: x\n  end\n  end\n  end"
    let expected = "   ┌─A─┐       ┌─B─┐\n┌─ alt: a ────────────┐\n│┌─ opt: b ──────────┐│\n││┌─ loop: c ───────┐││\n│││  │     x     │  │││\n│││  │──────────▶│  │││\n││└─────────────────┘││\n│└───────────────────┘│\n└─────────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A frame's walls are their own cells: the lane ladder pays for them instead of
# standing the boxes at the card's first column, so a narrow card still holds the
# whole frame and no line crosses the width.
def test_sequence_frame_narrow_width [] {
    let source = "sequenceDiagram\n  A->>B: one\n  alt ok\n  A->>B: two\n  else no\n  B-->>A: three\n  end"
    let expected = " ┌─A─┐ ┌─B─┐\n   │ one │\n   │────▶│\n┌─ alt: ok ─┐\n│  │ two │  │\n│  │────▶│  │\n├─ else: no ┤\n│  │three│  │\n│  │◀─ ─ │  │\n└───────────┘"
    let card = (render $source 18)
    assert equal $card $expected
    assert_card_fits $card 18
}

# A `rect` with a text argument keeps no keyword on its wall: the text alone names
# the frame.
def test_sequence_rect_label_frame [] {
    let source = "sequenceDiagram\n  rect ok\n  A->>B: x\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n┌─ ok ────────────┐\n│  │     x     │  │\n│  │──────────▶│  │\n└─────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A frame's walls clear every cell its members paint: the hook and text of a message
# into its own lane, and a note beside a lane, both stay inside the wall, which
# stands one column past the furthest of them.
def test_sequence_frame_clears_its_members [] {
    let source = "sequenceDiagram\n  opt\n  A->>A: self\n  note right of A: hi\n  end"
    let expected = " ┌─A─┐\n┌─ opt ─────┐\n│  │└─▶ self│\n│  │  ┌ hi ┐│\n└───────────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A frame that holds a second frame and a note beside a lane keeps one column per
# level: the note box paints past both walls, and each depth clears it by one more
# column, so the nested right walls stand one column apart and the note stays inside
# the inner frame.
def test_sequence_nested_frame_clears_a_right_note [] {
    let source = "sequenceDiagram\n  opt\n  opt\n  A->>B: go\n  note right of B: hi\n  end\n  end"
    let expected = "  ┌─A─┐       ┌─B─┐\n┌─ opt ───────────────────┐\n│┌─ opt ─────────────────┐│\n││  │    go     │        ││\n││  │──────────▶│        ││\n││  │           │  ┌ hi ┐││\n│└───────────────────────┘│\n└─────────────────────────┘"
    let card = (render $source 60)
    assert equal $card $expected
    assert_card_fits $card 60
}

# The same holds on the left, where the note slides back to the columns the frames
# reserve: the walls stand one column apart on both sides, so the note box never
# takes a cell a wall draws in.
def test_sequence_nested_frame_clears_a_left_note [] {
    let source = "sequenceDiagram\n  opt\n  opt\n  A->>A: hi\n  note left of A: longish note\n  end\n  end"
    let expected = "  ┌─A─┐\n┌─ opt ────────────┐\n│┌─ opt ──────────┐│\n││  │└─▶ hi       ││\n││┌ longish note ┐││\n│└────────────────┘│\n└──────────────────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A note beside a lane slides back inside the column a frame reserves, so a single
# frame keeps its own wall cell and the note's box starts one cell in.
def test_sequence_frame_keeps_a_left_note_inside [] {
    let source = "sequenceDiagram\n  opt\n  note left of A: longish note\n  A->>B: hi\n  end"
    let expected = " ┌─A─┐       ┌─B─┐\n┌─ opt ───────────┐\n│┌ longish note ┐ │\n│  │    hi     │  │\n│  │──────────▶│  │\n└─────────────────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A frame that never closes, and a close token with no frame open, are both
# malformed: the block falls back to its source and the tool rejects it.
def test_sequence_malformed_frames_fall_back [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "sequenceDiagram\n  A->>B: x\n  end"
        "sequenceDiagram\n  alt ok\n  A->>B: x"
        "sequenceDiagram\n  else no\n  A->>B: x"
        "sequenceDiagram\n  opt ok\n  else no\n  end"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
        assert equal ((render $source 80) | lines) ([$marker] | append ($source | lines))
    }
    assert error { render_mermaid "sequenceDiagram\n  A->>B: x\n  end" }
    assert equal (rejection_of "sequenceDiagram\n  A->>B: x\n  end") "cannot render: sequenceDiagram\n  line 3: end\n  why: no frame is open here"
    assert equal (rejection_of "sequenceDiagram\n  alt ok\n  A->>B: x") "cannot render: sequenceDiagram\n  line 2: alt ok\n  why: alt frame never closed"
}
