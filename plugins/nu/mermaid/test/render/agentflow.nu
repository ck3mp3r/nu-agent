# The agentflow family's cases: `agentflow` and `agentflow-beta` read flowchart
# nodes and edges, `flow` containers and `@{ shape: <alias> }` node tails through
# the flowchart engine by one statement translation. This file is sourced into
# `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# An `agentflow TB` block whose nodes carry shape tails draws each node in the
# engine shape its alias maps to: `task` the round box, `tool` the subroutine
# box, `input` the leaning box, the labels stripped of their quotes.
def test_agentflow_basic_aliases_tb [] {
    let source = "agentflow TB\n a[\"Ask\"]@{ shape: task }\n b[\"Search\"]@{ shape: tool }\n c[\"Answer\"]@{ shape: input }\n a --> b\n b --> c"
    let expected = "┌─────┐\n│ Ask │\n└──┬──┘\n   └─┐\n     ▼\n┌┬────────┬┐\n││ Search ││\n└┴───┬────┴┘\n    ┌┘\n    ▼\n╱────────╱\n│ Answer │\n╱────────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `flow <id>["<title>"]` opens the flowchart container of that name and title,
# nested to any depth, the quotes of the title stripped.
def test_agentflow_nested_flows_keep_the_walls_and_titles [] {
    let source = "agentflow TB\n flow outer[\"Outer\"]\n  flow inner[\"Inner\"]\n   a[\"A\"]@{ shape: task }\n   b[\"B\"]@{ shape: tool }\n   a --> b\n  end\n end"
    let expected = "┌─ Outer ─────┐\n│ ┌─ Inner ─┐ │\n│ │ ┌───┐   │ │\n│ │ │ A │   │ │\n│ │ └─┬─┘   │ │\n│ │   └┐    │ │\n│ │    ▼    │ │\n│ │ ┌┬───┬┐ │ │\n│ │ ││ B ││ │ │\n│ │ └┴───┴┘ │ │\n│ └─────────┘ │\n└─────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Every alias of the table draws its own engine shape: `task` round, `tool`
# subroutine, `input` leaning, `decision` curly, `refdoc` the stadium box its
# closest glyph allows, and `action` the hexagon.
def test_agentflow_every_alias_shape [] {
    let source = "agentflow TB\n n1[Task]@{ shape: task }\n n2[Tool]@{ shape: tool }\n n3[Input]@{ shape: input }\n n4[Decision]@{ shape: decision }\n n5[Refdoc]@{ shape: refdoc }\n n6[Action]@{ shape: action }"
    let expected = "┌──────┐  ┌┬──────┬┐  ╱───────╱  ┌──────────┐  ╭────────╮  ╱────────╲\n│ Task │  ││ Tool ││  │ Input │  │ Decision │  │ Refdoc │  │ Action │\n└──────┘  └┴──────┴┘  ╱───────╱  └──────────┘  ╰────────╯  ╲────────╱"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `-.-` edge draws the flowchart's headless dotted run, the label its pipe
# carries riding the row the run reaches the target wall on.
def test_agentflow_headless_dotted_edge [] {
    let source = "agentflow TB\n a[Alpha]\n b[Beta]\n a -.- b"
    let expected = "┌───────┐\n│ Alpha │\n└───┬───┘\n   ┌┘\n   ┆\n┌──────┐\n│ Beta │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let piped = "agentflow TB\n a[Alpha]\n b[Beta]\n a -.-|step| b"
    assert equal (render $piped 80) (render "flowchart TB\n a[Alpha] -.-|step| b[Beta]" 80)
}

# A `--x` edge draws the flowchart's cross end at the target.
def test_agentflow_failure_edge_cross_end [] {
    let source = "agentflow TB\n a[Try]\n b[Fail]\n a --x b"
    let expected = "┌─────┐\n│ Try │\n└──┬──┘\n   │\n   x\n┌──────┐\n│ Fail │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A label mid-arrow draws as the flowchart's own labelled edge, and a chain draws
# the pairs its adjacent endpoints name.
def test_agentflow_labelled_edge_and_chain [] {
    let labelled = "agentflow TB\n a[A] -- t --> b[B]"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼ t\n┌───┐\n│ B │\n└───┘"
    assert equal (render $labelled 80) $expected
    let chain = "agentflow TB\n a[A] --> b[B] --> c[C]"
    let chained = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ C │\n└───┘"
    assert equal (render $chain 80) $chained
}

# The header takes a direction word from the flowchart's four and defaults to
# `TB`; both header tokens read the same block.
def test_agentflow_header_directions_and_default [] {
    let body = "\n a[A]\n b[B]\n a --> b"
    let card = (render ("agentflow" + $body) 80)
    assert equal $card (render ("agentflow TB" + $body) 80)
    assert equal $card (render ("agentflow-beta" + $body) 80)
    assert not ($card | str contains "unrendered")
    assert_card_fits $card 80
    for word in [TD BT LR RL] {
        let source = "agentflow " + $word + $body
        assert equal (render_mermaid $source) { result: "rendered" }
    }
}

# The tool call accepts the agentflow header and draws the block through the
# flowchart engine rather than rejecting it as an unknown family.
def test_render_mermaid_accepts_the_agentflow_header [] {
    let source = "agentflow TB\n a[\"A\"]@{ shape: task }\n b[\"B\"]@{ shape: tool }\n a --> b"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# An alias outside the table rejects naming the statement as written, its line,
# and the unknown shape.
def test_agentflow_unknown_alias_rejects [] {
    let source = "agentflow\n a[A]@{ shape: blob }"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: agentflow\n  line 2: a[A]@{ shape: blob }\n  why: unknown agentflow shape"
}

# A tail the shape grammar does not name rejects under the declared family: a
# tail left open, and a tail carrying a key other than `shape`.
def test_agentflow_malformed_tail_rejects [] {
    let open = "agentflow\n a[A]@{ shape: task"
    assert error { render_mermaid $open }
    assert equal (rejection_of $open) "cannot render: agentflow\n  line 2: a[A]@{ shape: task\n  why: not a recognizable agentflow statement"
    let keyed = "agentflow\n a[A]@{ shape: task, label: x }"
    assert error { render_mermaid $keyed }
    assert equal (rejection_of $keyed) "cannot render: agentflow\n  line 2: a[A]@{ shape: task, label: x }\n  why: not a recognizable agentflow statement"
}

# A `flow` the block never closes rejects naming the header the block wrote and
# the line it sits on, never the `subgraph` the translation made of it.
def test_agentflow_unclosed_flow_rejects [] {
    let source = "agentflow\n flow f\n  a --> b"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: agentflow\n  line 2: flow f\n  why: flow never closed"
}
