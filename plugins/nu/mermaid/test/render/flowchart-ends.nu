# The flowchart family's edge-end cases: an edge whose ends are not one `▼` draws
# the glyph each end names, on both ends of the run. A circle end is `o`, a cross
# end is `x`, and an arrow end keeps the head the layout draws. The source end
# takes the first cell the edge holds after it leaves the source's border, so it
# stands under the `┬` joint the box's border carries and the run below it keeps
# its style. Every end glyph is a solid cell, on a dotted edge too: only the run
# cells take the dashed form. An end form takes a pipe label after it, and the
# same glyphs name their dotted form with a dot inside the dash run: `<- . ->`,
# `o-.o`, `x-.x` and their arrowed twins draw the same ends on a dashed run. It is
# sourced into `test/render.nu` after the plugin itself. Run the suite from its
# entry file: `nu plugins/nu/mermaid/test/render.nu`.

# `A <--> B` names an arrow at both ends: the source end draws the upward head in
# the cell under the border's `┬` joint, and the target end keeps `▼`.
def test_flowchart_ends_bidirectional_tb [] {
    let source = "flowchart TB\n  A <--> B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ▲\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A <-- B` names the reversed solid head alone: the source end draws the upward head
# in the cell under the border's `┬` joint, and the target end carries no head — the
# run's own line reaches the wall in its place.
def test_flowchart_ends_source_head_tb [] {
    let source = "flowchart TB\n  a <-- b"
    let expected = "┌───┐\n│ a │\n└─┬─┘\n  ▲\n  │\n┌───┐\n│ b │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same reversed head takes a pipe label after it, the label riding the row the run
# reaches the target on beside the line.
def test_flowchart_ends_source_head_pipe_label_tb [] {
    let source = "flowchart TB\n  a <--|go| b"
    let expected = "┌───┐\n│ a │\n└─┬─┘\n  ▲\n  │ go\n┌───┐\n│ b │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A o--o B` names a circle at both ends: both head cells read `o`.
def test_flowchart_ends_circles_tb [] {
    let source = "flowchart TB\n  A o--o B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  o\n  o\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A x--x B` names a cross at both ends: both head cells read `x`.
def test_flowchart_ends_crosses_tb [] {
    let source = "flowchart TB\n  A x--x B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  x\n  x\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A --o B` names a circle at the target only: the source end keeps the plain run
# and the target head cell reads `o`.
def test_flowchart_ends_target_circle_tb [] {
    let source = "flowchart TB\n  A --o B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  o\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A --x B` names a cross at the target only, the same way.
def test_flowchart_ends_target_cross_tb [] {
    let source = "flowchart TB\n  A --x B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  x\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A o-->o B` is `o--o` with an arrow through each circle: one cell, one glyph, so
# the card reads as the circle form and draws the extra arrow nowhere.
def test_flowchart_ends_arrow_through_circle_tb [] {
    let source = "flowchart TB\n  A o-->o B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  o\n  o\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A x-->x B` collapses the same way, on the cross glyph.
def test_flowchart_ends_arrow_through_cross_tb [] {
    let source = "flowchart TB\n  A x-->x B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  x\n  x\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `A o-->x B` names a circle at the source and a cross at the target: each end
# draws the glyph its own side names.
def test_flowchart_ends_arrow_through_mixed_tb [] {
    let source = "flowchart TB\n  A o-->x B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  o\n  x\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A dotted edge may carry its text between pipes. The run stays `┆` and the head
# beside the text stays the solid `▼`.
def test_flowchart_ends_dotted_pipe_label_tb [] {
    let source = "flowchart TB\n  A -.->|t| B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ┆\n  ▼ t\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same bidirectional edge read left to right: the source end draws `◀` in the
# first gutter cell, and the head the gutter ends on stays `▶`.
def test_flowchart_ends_bidirectional_lr [] {
    let source = "flowchart LR\n  A <--> B"
    let expected = "┌───┐  ┌───┐\n│ A │◀▶│ B │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bidirectional edge that is no layer step leaves its source along a rail: the
# source end draws `◀` in the cell past the source's own border, beside the corner
# the rail turns up in, and the rail still lands `◀` on its target.
def test_flowchart_ends_bidirectional_rail_tb [] {
    let source = "flowchart TB\n  A --> B\n  B --> C\n  C <--> A"
    let expected = "┌───┐\n│ A │◀┐\n└─┬─┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ B │ │\n└─┬─┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ C │◀┘\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same rail read left to right: the departure joint sits on the source's own
# bottom border, and the source end draws `▲` in the first cell under it.
def test_flowchart_ends_bidirectional_rail_lr [] {
    let source = "flowchart LR\n  A --> B\n  B --> C\n  C <--> A"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ A │─▶│ B │─▶│ C │\n└───┘  └───┘  └─┬─┘\n  ▲             ▲\n  └─────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A block that mixes a new end form with a plain edge keeps the plain edge's
# glyphs exactly as they are pinned anywhere else.
def test_flowchart_ends_mix_solid_tb [] {
    let source = "flowchart TB\n  A --> B\n  B o--o C"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└─┬─┘\n  o\n  o\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bidirectional edge takes a pipe label after its glyphs: both heads keep the
# cells the run gives them and the text stands beside the target head.
def test_flowchart_ends_pipe_bidirectional_tb [] {
    let source = "flowchart TB\n  A <-->|t| B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ▲\n  ▼ t\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A circle-ended edge takes the pipe label the same way: the heads stay `o`.
def test_flowchart_ends_pipe_circle_tb [] {
    let source = "flowchart TB\n  A o--o|t| B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  o\n  o t\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Every end form of the table takes the pipe label. The arrow an end form writes
# through a glyph collapses into that glyph as it does unlabelled.
def test_flowchart_ends_pipe_glyph_forms_tb [] {
    let cases = [
        ["A o-->o|t| B" "┌───┐\n│ A │\n└─┬─┘\n  o\n  o t\n┌───┐\n│ B │\n└───┘"]
        ["A x--x|t| B" "┌───┐\n│ A │\n└─┬─┘\n  x\n  x t\n┌───┐\n│ B │\n└───┘"]
        ["A x-->x|t| B" "┌───┐\n│ A │\n└─┬─┘\n  x\n  x t\n┌───┐\n│ B │\n└───┘"]
        ["A o-->x|t| B" "┌───┐\n│ A │\n└─┬─┘\n  o\n  x t\n┌───┐\n│ B │\n└───┘"]
        ["A --o|t| B" "┌───┐\n│ A │\n└─┬─┘\n  │\n  o t\n┌───┐\n│ B │\n└───┘"]
        ["A --x|t| B" "┌───┐\n│ A │\n└─┬─┘\n  │\n  x t\n┌───┐\n│ B │\n└───┘"]
    ]
    for case in $cases {
        let card = (render $"flowchart TB\n  ($case.0)" 80)
        assert equal $card $case.1
        assert_card_fits $card 80
    }
}

# `A <-.-> B` is the dotted bidirectional edge: the ends keep their solid glyphs
# and the run takes the dashed form.
def test_flowchart_ends_dotted_bidirectional_tb [] {
    let source = "flowchart TB\n  A <-.-> B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ▲\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The dot-inset glyph rows name the same ends the two-dash rows do, on a dashed
# run: a circle or cross at each end, and an arrow at the target when only the
# source names a glyph.
def test_flowchart_ends_dotted_glyphs_tb [] {
    let cases = [
        ["A o-.o B" "┌───┐\n│ A │\n└─┬─┘\n  o\n  o\n┌───┐\n│ B │\n└───┘"]
        ["A x-.x B" "┌───┐\n│ A │\n└─┬─┘\n  x\n  x\n┌───┐\n│ B │\n└───┘"]
        ["A o-.-> B" "┌───┐\n│ A │\n└─┬─┘\n  o\n  ▼\n┌───┐\n│ B │\n└───┘"]
        ["A x-.-> B" "┌───┐\n│ A │\n└─┬─┘\n  x\n  ▼\n┌───┐\n│ B │\n└───┘"]
    ]
    for case in $cases {
        let card = (render $"flowchart TB\n  ($case.0)" 80)
        assert equal $card $case.1
        assert_card_fits $card 80
    }
}

# A dotted end form takes the pipe label too: the text stands beside the target
# head and the ends keep their solid glyphs.
def test_flowchart_ends_dotted_pipe_tb [] {
    let cases = [
        ["A <-.->|t| B" "┌───┐\n│ A │\n└─┬─┘\n  ▲\n  ▼ t\n┌───┐\n│ B │\n└───┘"]
        ["A o-.o|t| B" "┌───┐\n│ A │\n└─┬─┘\n  o\n  o t\n┌───┐\n│ B │\n└───┘"]
    ]
    for case in $cases {
        let card = (render $"flowchart TB\n  ($case.0)" 80)
        assert equal $card $case.1
        assert_card_fits $card 80
    }
}

# A dotted edge that is no layer step draws its rail in the dashed form: every
# run cell reads `┄`, while the corners and the two heads stay solid.
def test_flowchart_ends_dotted_rail_lr [] {
    let source = "flowchart LR\n  A --> B\n  B --> C\n  C <-.-> A"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ A │─▶│ B │─▶│ C │\n└───┘  └───┘  └─┬─┘\n  ▲             ▲\n  └┄┄┄┄┄┄┄┄┄┄┄┄┄┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A labelled end form beside a plain labelled edge draws each edge its own way:
# the plain edge keeps `▼` and the glyph edge its `o`.
def test_flowchart_ends_pipe_mix_tb [] {
    let source = "flowchart TB\n  A -->|t| B\n  B o--o|t| C"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼ t\n┌───┐\n│ B │\n└─┬─┘\n  o\n  o t\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A state diagram has no edge-end form, so a separator that names one rejects its
# whole block: the card carries the source verbatim.
def test_flowchart_ends_state_stays_rejected [] {
    let source = "stateDiagram-v2\n  A o--o B"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  A o--o B"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An end glyph names its form on a separator of exactly two dashes. Three is no
# form this renderer names, so `A <---> B` is not `A <--> B`: the block rejects
# rather than drawing the two-dash card a longer run used to slide into.
def test_flowchart_ends_long_arrow_rejects [] {
    let source = "flowchart TB\n  A <---> B"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  A <---> B"
    let card = (render $source 80)
    assert equal $card $expected
    let statement = ($source | lines | last | str trim)
    assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
    assert_card_fits $card 80
}

# A four-dash run between two circles is no form either, for the same reason.
def test_flowchart_ends_long_circle_rejects [] {
    let source = "flowchart TB\n  A o----o B"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  A o----o B"
    let card = (render $source 80)
    assert equal $card $expected
    let statement = ($source | lines | last | str trim)
    assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
    assert_card_fits $card 80
}

# The cross glyph on a four-dash run reads the same as the circle.
def test_flowchart_ends_long_cross_rejects [] {
    let source = "flowchart TB\n  A x----x B"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  A x----x B"
    let card = (render $source 80)
    assert equal $card $expected
    let statement = ($source | lines | last | str trim)
    assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
    assert_card_fits $card 80
}

# A circle at the target only, on a three-dash run. `o` and `x` are endpoint ids
# too, so this statement must reject as a whole: neither an end form nor a split
# into the plain chain `A --- o --- B`.
def test_flowchart_ends_long_cross_end_rejects [] {
    let source = "flowchart TB\n  A ---o B"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  A ---o B"
    let card = (render $source 80)
    assert equal $card $expected
    let statement = ($source | lines | last | str trim)
    assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
    assert_card_fits $card 80
}

# A listed glyph pair keeps its own two-dash separator too: the arrow through each
# circle is a two-dash form, so the three-dash separator rejects.
def test_flowchart_ends_long_arrow_through_glyph_rejects [] {
    let source = "flowchart TB\n  A o--->o B"
    let expected = "mermaid: unrendered — source follows\nflowchart TB\n  A o--->o B"
    let card = (render $source 80)
    assert equal $card $expected
    let statement = ($source | lines | last | str trim)
    assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
    assert_card_fits $card 80
}

# A separator that carries an end glyph beside a head this renderer does not name
# stays rejected, before and after the two-dash rule: the rule narrows what draws,
# it does not open a way through for a glyph the table never listed.
def test_flowchart_ends_glyph_kept_rejected [] {
    for source in ["flowchart TB\n  A o---> B" "flowchart TB\n  A -->o B"] {
        let expected = $"mermaid: unrendered — source follows\n($source)"
        let card = (render $source 80)
        assert equal $card $expected
        let statement = ($source | lines | last | str trim)
        assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
        assert_card_fits $card 80
    }
}

# The dot form pins its own runs: three dashes between two circles is no form, and
# neither is a dot run carrying a second dash after the dot. An arrow into an end
# glyph with no glyph on the left is no form either.
def test_flowchart_ends_dotted_run_rejects [] {
    for source in ["flowchart TB\n  A -->x B" "flowchart TB\n  A o---o B" "flowchart TB\n  A o-.--o B"] {
        let expected = $"mermaid: unrendered — source follows\n($source)"
        let card = (render $source 80)
        assert equal $card $expected
        let statement = ($source | lines | last | str trim)
        assert equal (rejection_of $source) $"cannot render: flowchart TB\n  line 2: ($statement)\n  why: not a recognizable flowchart statement"
        assert_card_fits $card 80
    }
}

# A state diagram takes neither the pipe tail nor the dotted end forms, so its
# block rejects rather than drawing a picture the dialect does not have.
def test_flowchart_ends_state_dotted_stays_rejected [] {
    for source in ["stateDiagram-v2\n  A <-->|t| B" "stateDiagram-v2\n  A o-.o B"] {
        let expected = $"mermaid: unrendered — source follows\n($source)"
        let card = (render $source 80)
        assert equal $card $expected
        assert_card_fits $card 80
    }
}
