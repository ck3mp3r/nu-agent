# The swimlanes family's cases: a `swimlane` header reads the flowchart body —
# `subgraph` lanes closed by `end`, nodes and edges — through the flowchart engine,
# so its card is the card the same body draws under `flowchart`. This file is
# sourced into `test/render.nu` after the plugin itself, so every case here sees the
# same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# Two lanes and a cross-lane edge under `swimlane TB` draw the byte-identical card
# the same body draws under `flowchart TB`, and nested lanes do the same.
def test_swimlane_two_lanes_matches_flowchart_card [] {
    for body in [
        "\n subgraph a [\"Lane A\"]\n  x --> y\n end\n subgraph b [\"Lane B\"]\n  p --> q\n end\n y --> p"
        "\n subgraph a [\"Lane A\"]\n  subgraph inner\n   x --> y\n  end\n end\n subgraph b [\"Lane B\"]\n  p --> q\n end\n y --> p"
    ] {
        let card = (render ("swimlane TB" + $body) 80)
        assert equal $card (render ("flowchart TB" + $body) 80)
        assert not ($card | str contains "unrendered")
        assert_card_fits $card 80
    }
}

# The header takes the flowchart's optional direction word and its default: a bare
# `swimlane` reads top to bottom, and `swimlane LR` lays the lanes out the way
# `flowchart LR` does.
def test_swimlane_direction_matches_flowchart_card [] {
    let body = "\n subgraph a [\"Lane A\"]\n  x --> y\n end\n subgraph b [\"Lane B\"]\n  p --> q\n end\n y --> p"
    for pair in [["swimlane" "flowchart"] ["swimlane LR" "flowchart LR"]] {
        let card = (render (($pair.0) + $body) 80)
        assert equal $card (render (($pair.1) + $body) 80)
        assert not ($card | str contains "unrendered")
        assert_card_fits $card 80
    }
}

# The tool call accepts the swimlane header and draws the lanes through the
# flowchart engine rather than rejecting the block as an unknown family.
def test_render_mermaid_accepts_the_swimlane_header [] {
    let source = "swimlane TB\n subgraph a [\"Lane A\"]\n  x --> y\n end"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# A statement the flowchart grammar rejects under the swimlane header names the
# family the block declared.
def test_swimlane_reject_names_the_declared_family [] {
    let source = "swimlane TB\n  A <---> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: swimlane TB\n  line 2: A <---> B\n  why: not a recognizable swimlane statement"
}

# The direction word is read the flowchart's way: a word outside the four it knows
# rejects the block and names the word as written.
def test_swimlane_unknown_direction_rejects [] {
    let source = "swimlane XYZ\n A --> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: swimlane XYZ\n  line 1: swimlane XYZ\n  why: unknown direction XYZ"
}
