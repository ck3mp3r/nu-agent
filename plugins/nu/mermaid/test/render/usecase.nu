# The usecase family's cases: a `usecase` header reads flowchart nodes and edges,
# `actor` declarations and `systemBoundary` containers through the flowchart engine
# by one statement translation. This file is sourced into `test/render.nu` after the
# plugin itself, so every case here sees the same renderer and the same helpers.
# Run the suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# An actor, an ellipse, a rect and a labelled edge inside one `systemBoundary`: the
# actor draws the square box its `as` text names, the boundary draws the container
# wall with its title, and the edge labels the run the flowchart grammar draws.
def test_usecase_actor_ellipse_rect_inside_a_boundary [] {
    let source = "usecase TB\n actor u as \"User\"\n systemBoundary sys[\"Shop\"]\n  s(Search)\n  b[Cart]\n  u -->|search| s\n end"
    let expected = "┌──────┐\n│ User │\n└──┬───┘\n   └───────┐\n           ▼ search\n┌─ Shop ───────────────┐\n│ ┌────────┐  ┌──────┐ │\n│ │ Search │  │ Cart │ │\n│ └────────┘  └──────┘ │\n└──────────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Two `systemBoundary` scopes nest, and a `direction` line inside the inner one is
# honored: the walls and titles are the flowchart tree's own.
def test_usecase_nested_boundaries_keep_the_walls_and_titles [] {
    let source = "usecase TB\n systemBoundary shop[\"Shop\"]\n  systemBoundary pay[\"Pay\"]\n   direction LR\n   card --> pay\n  end\n end"
    let expected = "┌─ Shop ───────┐\n│ ┌─ Pay ────┐ │\n│ │ ┌──────┐ │ │\n│ │ │ card │ │ │\n│ │ └──────┘ │ │\n│ └──────────┘ │\n└──────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `actor <id> as <text>` draws the box the id names, labelled with the text the
# quotes wrap.
def test_usecase_actor_quoted_label [] {
    let source = "usecase TB\n actor bob as \"Bob Smith\"\n bob --> pay"
    let expected = "┌───────────┐\n│ Bob Smith │\n└─────┬─────┘\n   ┌──┘\n   ▼\n┌─────┐\n│ pay │\n└─────┘"
    assert equal (render $source 80) $expected
}

# A bare `actor <id>` draws the box labelled with the id itself.
def test_usecase_actor_bare_label [] {
    let source = "usecase TB\n actor bob\n bob --> pay"
    let expected = "┌─────┐\n│ bob │\n└──┬──┘\n   │\n   ▼\n┌─────┐\n│ pay │\n└─────┘"
    assert equal (render $source 80) $expected
}

# A header with no direction word reads top to bottom, the flowchart's own default.
def test_usecase_header_direction_defaults_to_tb [] {
    let body = "\n actor u as \"User\"\n u --> s\n s(Search)"
    let card = (render ("usecase" + $body) 80)
    assert equal $card (render ("usecase TB" + $body) 80)
    assert not ($card | str contains "unrendered")
    assert_card_fits $card 80
}

# The tool call accepts the usecase header and draws the block through the
# flowchart engine rather than rejecting it as an unknown family.
def test_render_mermaid_accepts_the_usecase_header [] {
    let source = "usecase TB\n actor u as \"User\"\n s(\"Search\")\n u --> s"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# A `systemBoundary` the block never closes rejects naming the header the block
# wrote and the line it sits on, never the `subgraph` the translation made of it.
def test_usecase_unclosed_system_boundary_rejects [] {
    let source = "usecase TB\n systemBoundary sys\n  a --> b"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: usecase TB\n  line 2: systemBoundary sys\n  why: systemBoundary never closed"
}

# An `actor ... as` with no text names no label, so the statement stays unread and
# rejects under the declared family.
def test_usecase_actor_empty_text_rejects [] {
    let source = "usecase TB\n actor bob as \"\"\n bob --> x"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: usecase TB\n  line 2: actor bob as \"\"\n  why: not a recognizable usecase statement"
}

# Any other statement the flow grammar rejects keeps its own text and its physical
# line, and the why names the family the header declared.
def test_usecase_reject_names_the_declared_family [] {
    let source = "usecase TB\n  A <---> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: usecase TB\n  line 2: A <---> B\n  why: not a recognizable usecase statement"
}
