# The state family's cases: `stateDiagram-v2` draws top to bottom, its `[*]`
# endpoints as the start and final pseudo-states, and the label a transition trails
# after its colon beside the arrowhead that transition lands. It is sourced into
# `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A state diagram flows top to bottom: its `[*]` endpoints are the initial and
# final pseudo-states, drawn as the filled and haloed circles.
def test_state_start_and_final [] {
    let source = "stateDiagram-v2\n  [*] --> s1\n  s1 --> s2\n  s2 --> [*]"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌────┐\n│ s1 │\n└────┘\n  │\n  ▼\n┌────┐\n│ s2 │\n└────┘\n  │\n  ▼\n┌───┐\n│ ◉ │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A transition leaves its box by the chain convention: the box's bottom border
# stays whole, the vertical starts one row below it at the box's own center
# column, and the arrowhead stands in the row under the vertical. No glyph joins
# the vertical to a border joint, so no state card ever draws a `┴`. The label
# rides the head's row beside the arrowhead, and the unlabeled twin draws the same
# card without the text, at every width the card fits.
def test_state_connector_draws_the_chain_convention [] {
    let source = "stateDiagram-v2\n    Running --> Next: finish"
    let expected = "┌─────────┐\n│ Running │\n└─────────┘\n     │\n     ▼ finish\n┌──────┐\n│ Next │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let twin = (render "stateDiagram-v2\n    Running --> Next" 80)
    assert equal $twin ($card | str replace --all " finish" "")
    assert not ($twin | str contains "┴")
    assert not ($card | str contains "┴")
    for width in [40 60] {
        assert equal (render $source $width) $card
    }
}

# A transition label follows the colon its statement carries, spaced or not, and
# is drawn on the row of its arrowhead beside the `▼` it names. A label that ends
# on a `[*]` endpoint works the same way: the pseudo-state is named before the
# edge is read, so the label never stands between the endpoint and its marker.
def test_state_transition_labels [] {
    let source = "stateDiagram-v2\n  [*] --> s1:start\n  s1 --> s2 : next\n  s2 --> [*]: done"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼ start\n┌────┐\n│ s1 │\n└────┘\n  │\n  ▼ next\n┌────┐\n│ s2 │\n└────┘\n  │\n  ▼ done\n┌───┐\n│ ◉ │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A label too long for the cells beside its arrowhead is cut to the run it owns
# and ends with `…`: the run stops a cell short of the arrowhead that follows it,
# so a long label never reaches the head of the next box.
def test_state_transition_label_truncation [] {
    let source = "stateDiagram-v2\n  [*] --> s1\n  s1 --> s2: averylongtransitionname\n  s1 --> s3"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌────┐\n│ s1 │\n└────┘\n  ├───────┐\n  ▼ aver… ▼\n┌────┐  ┌────┐\n│ s2 │  │ s3 │\n└────┘  └────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A labelled transition on a rank-skip rail takes the cells of the rail's own run,
# between the boxes' edge and the channel it turns into. The run leaves a cell of
# dash either side of the label, and the rail's descent never crosses it.
def test_state_transition_rail_label [] {
    let source = "stateDiagram-v2\n  [*] --> s1\n  s1 --> s2\n  s2 --> [*]: done\n  s2 --> x1\n  s2 --> y1\n  x1 --> x2\n  y1 --> y2\n  x2 --> [*]\n  y2 --> [*]"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌────┐\n│ s1 │\n└────┘\n  │\n  ▼\n┌────┐\n│ s2 │────done─┐\n└────┘         │\n  ├───────┐    │\n  ▼       ▼    │\n┌────┐  ┌────┐ │\n│ x1 │  │ y1 │ │\n└────┘  └────┘ │\n  │       │    │\n  ▼       ▼    │\n┌────┐  ┌────┐ │\n│ x2 │  │ y2 │ │\n└────┘  └────┘ │\n  ├───────┘    │\n  ▼            │\n┌───┐          │\n│ ◉ │◀─────────┘\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The colon of a box label keeps naming the box: a statement whose endpoints carry
# a colon of their own has no transition label to split off, so `A[x: y]` still
# draws the box it names. A statement that pairs a flowchart label form with a
# colon suffix, and one that puts a colon label on a chain, name no single
# transition to hang the text on, so each still rejects its whole block.
def test_state_transition_label_forms_stay_unsupported [] {
    let piped = "mermaid: unrendered — source follows\nstateDiagram-v2\n  s1 -->|t| s2: done"
    assert equal (render "stateDiagram-v2\n  s1 -->|t| s2: done" 80) $piped
    let dashed = "mermaid: unrendered — source follows\nstateDiagram-v2\n  s1 -- t --> s2: done"
    assert equal (render "stateDiagram-v2\n  s1 -- t --> s2: done" 80) $dashed
    let chained = "mermaid: unrendered — source follows\nstateDiagram-v2\n  s1 --> s2 --> s3: go"
    assert equal (render "stateDiagram-v2\n  s1 --> s2 --> s3: go" 80) $chained
    let expected = "┌──────┐\n│ x: y │\n└──────┘\n   │\n   ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render "stateDiagram-v2\n  A[x: y] --> B" 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A state names its own label: `state <id> as <alias>` gives the state an alias,
# and the card shows the alias in place of the id. The alias belongs to the state,
# so a bare mention of the id later keeps it.
def test_state_alias_labels_the_node [] {
    let source = "stateDiagram-v2\n  s1 --> s2\n  state s2 as Done"
    let expected = "┌────┐\n│ s1 │\n└────┘\n  │\n  ▼\n┌──────┐\n│ Done │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let mentioned = "stateDiagram-v2\n  state s2 as Done\n  s2 --> s3"
    let expected_mention = "┌──────┐\n│ Done │\n└──────┘\n   │\n   ▼\n┌────┐\n│ s3 │\n└────┘"
    let kept = (render $mentioned 80)
    assert equal $kept $expected_mention
    assert_card_fits $kept 80
    let words = (render "stateDiagram-v2\n  state s2 as Long Name\n  s2 --> s3" 80)
    assert equal $words "┌───────────┐\n│ Long Name │\n└───────────┘\n     │\n     ▼\n┌────┐\n│ s3 │\n└────┘"
    assert_card_fits $words 80
}

# Mermaid writes the alias the other way round: `state "<text>" as <id>` puts the
# shown text first in quotes and the id after `as`. The quoted text is the label the
# card shows where the id would stand, exactly as the id-first alias does.
def test_state_quoted_first_alias_renders [] {
    let source = "stateDiagram-v2\n  state \"Draft\" as D\n  D --> D2"
    let expected = "┌───────┐\n│ Draft │\n└───────┘\n    │\n    ▼\n┌────┐\n│ D2 │\n└────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The quoted text keeps its spaces: a multi-word alias shows whole, and the box
# grows around it the way a multi-word id-first alias does.
def test_state_quoted_first_multiword_renders [] {
    let source = "stateDiagram-v2\n  state \"Long Draft Name\" as D\n  D --> D2"
    let expected = "┌─────────────────┐\n│ Long Draft Name │\n└─────────────────┘\n     │\n     ▼\n┌────┐\n│ D2 │\n└────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A quoted alias with no text names no label to show, so the block stays
# unaccepted and prints as it arrived.
def test_state_quoted_empty_alias_rejects [] {
    let source = "stateDiagram-v2\n  state \"\" as D"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  state \"\" as D"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `<<fork>>` annotation declares its state a one-row bar rather than a box: the
# card draws a five-cell double-line run where the box would stand, and the
# transitions leaving it join that run at the mixed junction `╪` — the bar's own
# double horizontal carrying the connector's single vertical.
def test_state_fork_bar_renders [] {
    let source = "stateDiagram-v2\n  state f <<fork>>\n  f --> a\n  f --> b"
    let expected = "══╪══\n  ├──────┐\n  ▼      ▼\n┌───┐  ┌───┐\n│ a │  │ b │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `<<join>>` annotation is the same bar read the other way: the transitions into
# it end on the row above, and their meeting cells are the bar's own `╪`.
def test_state_join_bar_renders [] {
    let source = "stateDiagram-v2\n  a --> j\n  b --> j\n  state j <<join>>"
    let expected = "┌───┐  ┌───┐\n│ a │  │ b │\n└───┘  └───┘\n  ├──────┘\n  ▼\n══╪══"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bar keeps its one row in a band whose tallest member wins: a plain state
# standing beside it keeps its three-row box, and the bar's descent leaves the
# band's top row through the row the bar occupies.
def test_state_bar_mix_with_plain_states [] {
    let source = "stateDiagram-v2\n  [*] --> f\n  [*] --> p\n  state f <<fork>>\n  f --> a\n  f --> b"
    let expected = "┌───┐\n│ ● │\n└───┘\n  ├──────┐\n  ▼      ▼\n══╪══  ┌───┐\n  │    │ p │\n  │    └───┘\n  ├──────┐\n  ▼      ▼\n┌───┐  ┌───┐\n│ a │  │ b │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bar source keeps the head over the box it points at, whatever cell of the bar
# its line leaves by: the meet cell is the bar's own, and the head stands over the
# target's wall along the elbow. An offset target never inherits the head of the
# transition that runs beside it, and the card is as wide as the label that rides
# that head needs.
def test_state_bar_source_keeps_the_head_over_each_target [] {
    let source = "stateDiagram-v2\n  state f <<fork>>\n  s --> a\n  f --> b"
    let expected = "════╪  ┌───┐\n    │  │ s │\n    │  └───┘\n    ├────┐\n    ▼    ▼\n┌───┐  ┌───┐\n│ a │  │ b │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    for width in [40 60] {
        assert equal (render $source $width) $card
    }
    let labelled = (render "stateDiagram-v2\n  state f <<fork>>\n  s --> a\n  f --> b: hello" 80)
    assert str contains $labelled "▼ hello"
    assert_card_fits $labelled 80
}

# A standalone description line names the state it trails after its colon, and the
# card shows the whole text as the state's label where the id would stand.
def test_state_description_labels_the_node [] {
    let source = "stateDiagram-v2\n  s1 : The read state"
    let expected = "┌────────────────┐\n│ The read state │\n└────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A bare `note : text` line is the description form with no direction word, so the
# state grammar reads it as a described node named `note`. The pin holds that
# reading exactly as it landed: the sequence family's note forms are a different
# grammar and never reach this path.
def test_state_bare_note_line_describes_a_node [] {
    let source = "stateDiagram-v2\n  note : text"
    let expected = "┌──────┐\n│ text │\n└──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A description line leaves the transitions on its state to read as they always
# have: the described state carries its text, and the edge out of it draws.
def test_state_description_mix_with_transitions [] {
    let source = "stateDiagram-v2\n  s1 : Read\n  s1 --> s2"
    let expected = "┌──────┐\n│ Read │\n└──────┘\n   │\n   ▼\n┌────┐\n│ s2 │\n└────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A description rides the same width ladder a bracket label does: too wide for the
# card, it is cut to the run it owns and ends with `…`, and every line still fits.
def test_state_description_truncation [] {
    let source = "stateDiagram-v2\n  s1 : averylongstatedescription\n  s1 --> s2"
    let expected = "┌──────────────────┐\n│ averylongstated… │\n└──────────────────┘\n     │\n     ▼\n┌────┐\n│ s2 │\n└────┘"
    let narrow = (render $source 20)
    assert equal $narrow $expected
    assert_card_fits $narrow 20
    let wide = (render $source 80)
    assert str contains $wide "averylongstatedescription"
    assert_card_fits $wide 80
}

# A rail whose way along its source's row is blocked turns down before the box and
# carries its label on the row it turns into, between the corner that starts the
# run and the channel that ends it. The cells on either side of the text stay dash,
# and the arrowhead back into the source keeps the cell past its border.
def test_state_transition_turned_rail_label [] {
    let source = "stateDiagram-v2\n  [*] --> A\n  [*] --> C\n  A --> A: xyz"
    let expected = "┌───┐\n│ ● │\n└───┘\n  ├──────┐\n  ▼      ▼\n┌───┐  ┌───┐\n│ A │◀┐│ C │─┐\n└───┘ │└───┘ │\n      └──xyz─┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A rail into its own source lands its arrowhead on the row its label would take,
# in the cell past the source's border. The head keeps that cell and the text
# starts past it, cut to the cells the run leaves: a label as long as the run never
# repaints the arrowhead and never fuses to the border. The cell the rail leaves by
# and the cell it comes back to are one cell, so it carries the arms of both and
# the descent below it stays joined to the run.
def test_state_transition_self_rail_label_keeps_the_head [] {
    let source = "stateDiagram-v2\n  A --> A: abcd\n  A --> Bravo"
    let expected = "┌───┐\n│ A │◀ab…─┤\n└───┘     │\n  │\n  ▼\n┌───────┐\n│ Bravo │\n└───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `[*]` is a state diagram's own syntax: a plain `graph` carrying it is unaccepted,
# and one unaccepted line prints the whole block as it arrived.
def test_graph_pseudo_state_falls_back [] {
    let source = "graph TD\n  [*] --> A"
    let expected = "mermaid: unrendered — source follows\ngraph TD\n  [*] --> A"
    assert equal (render $source 80) $expected
}

# A composite state draws its members inside a wall box the enclosing flow sizes,
# and its own `[*]` markers with it: the `●` and `◉` glyphs ride inside the wall,
# and the transitions that cross the boundary anchor at the wall — the pseudo-state
# outside is never the one a member declares.
def test_state_composite_renders [] {
    let source = "stateDiagram-v2\n  [*] --> C\n  state C {\n    [*] --> A\n    A --> [*]\n  }\n  C --> B"
    let expected = "┌───┐\n│ ● │\n└───┘\n  │\n  ▼\n┌─ C ───┐\n│ ┌───┐ │\n│ │ ● │ │\n│ └───┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ A │ │\n│ └───┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ ◉ │ │\n│ └───┘ │\n└───────┘\n    │\n    ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A member's transitions draw inside the wall, a colon label riding the standing
# label machinery beside the inner arrowhead. An edge that names a member from
# outside the wall anchors at that member's composite instead: first declaration
# owns the member, so the outer mention is a boundary edge.
def test_state_composite_membership [] {
    let source = "stateDiagram-v2\n  state C {\n    A\n    B\n    A --> B: fire\n  }\n  X --> A\n  C --> Y"
    let expected = "┌───┐\n│ X │\n└───┘\n  │\n  ▼\n┌─ C ──────┐\n│ ┌───┐    │\n│ │ A │    │\n│ └───┘    │\n│   │      │\n│   ▼ fire │\n│ ┌───┐    │\n│ │ B │    │\n│ └───┘    │\n└──────────┘\n    │\n    ▼\n┌───┐\n│ Y │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Composites nest to any depth: each level draws at the budget the level above
# leaves it, so at width 24 the long member label is cut with `…` and every line
# still fits. The same block at width 48 keeps its labels whole and fits too.
def test_state_composite_nested [] {
    let source = "stateDiagram-v2\n  state C {\n    [*] --> A\n    state D {\n      AVeryLongStateName --> Z\n    }\n  }"
    let expected = "┌─ C ────────────────┐\n│ ┌───┐  ┌─ D ─────┐ │\n│ │ ● │  │ ┌─────┐ │ │\n│ └───┘  │ │ AV… │ │ │\n│   │    │ └─────┘ │ │\n│   │    │    │    │ │\n│   │    │    ▼    │ │\n│   │    │ ┌───┐   │ │\n│   │    │ │ Z │   │ │\n│   │    │ └───┘   │ │\n│   │    └─────────┘ │\n│   │                │\n│   ▼                │\n│ ┌───┐              │\n│ │ A │              │\n│ └───┘              │\n└────────────────────┘"
    let narrow = (render $source 24)
    assert equal $narrow $expected
    assert_card_fits $narrow 24
    let wide = (render $source 48)
    assert str contains $wide "AVeryLongStateName"
    assert_card_fits $wide 48
}

# The state grammar's rejections keep the family's discipline, at the root and
# inside a composite: a dangling `}`, an unclosed composite, the multi-line
# `note ... end note` block, a floating `note "text"`, a stereotype, and the `--`
# concurrency separator each print the block as it arrived. The single-line note
# forms are accepted (see `test_state_note_rides_its_state_band`).
def test_state_composite_unsupported_falls_back [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "stateDiagram-v2\n  A --> B\n  }"
        "stateDiagram-v2\n  state C {\n    A --> B"
        "stateDiagram-v2\n  state C {\n    note right of C\n      text\n    end note\n  }"
        "stateDiagram-v2\n  A --> B\n  note right of A\n    text\n  end note"
        "stateDiagram-v2\n  A --> B\n  note \"text\""
        "stateDiagram-v2\n  state C {\n    state F <<choice>>\n  }"
        "stateDiagram-v2\n  state C {\n    A\n    --\n    B\n  }"
        "stateDiagram-v2\n  A --> B\n  note over A : text"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
}

# A composite's id is a member-collision id like any other: `state my-state {`
# holding a bare `my-state` names its own wall as a member, so the block rejects
# rather than drawing an empty wall with its namesake dropped.
def test_state_composite_hyphenated_namesake_rejects [] {
    let source = "stateDiagram-v2\n  state my-state {\n    my-state\n  }"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  state my-state {\n    my-state\n  }"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An alias line declares its state: `state ab as X` inside `state ab {` names the
# wall it stands in, so the block rejects even though the line is no endpoint.
def test_state_alias_namesake_rejects [] {
    let source = "stateDiagram-v2\n  state ab {\n    state ab as X\n    [*] --> ab\n  }"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  state ab {\n    state ab as X\n    [*] --> ab\n  }"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same declaration collides when the id is hyphenated: the id characters
# admit the dash, so the alias line names the wall it stands in either way.
def test_state_alias_namesake_hyphenated_rejects [] {
    let source = "stateDiagram-v2\n  state a-b {\n    state a-b as X\n    [*] --> a-b\n  }"
    let expected = "mermaid: unrendered — source follows\nstateDiagram-v2\n  state a-b {\n    state a-b as X\n    [*] --> a-b\n  }"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `note right of <id> : <text>` annotation draws one `note: ` row inside its
# state's band, under that state's box: the state's box is as wide as the note row
# it carries, and the band it stands in grows by that row, so the transition to the
# next band starts below the note. `left` and `right` are both accepted for syntax
# and draw the same row — the card has no left or right margin vocabulary yet.
def test_state_note_rides_its_state_band [] {
    let source = "stateDiagram-v2\n  s1 --> s2\n  note right of s1 : busy"
    let expected = "┌────┐\n│ s1 │\n└────┘\n note: busy\n  │\n  ▼\n┌────┐\n│ s2 │\n└────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let leftward = "stateDiagram-v2\n  s1 --> s2\n  note left of s1 : busy"
    assert equal (render $leftward 80) $card
}

# A note wider than the card it stands in rides the width ladder: the text is cut
# with `…`, the box shrinks with it, and no line draws past the width. The whole
# text is drawn when the card is wide enough for it.
def test_state_note_cut_to_the_card_width [] {
    let source = "stateDiagram-v2\n  s1 --> s2\n  note right of s1 : averylongnotetextthatwillnotfit"
    let expected = "┌────┐\n│ s1 │\n└────┘\n note: averylongnotetextt…\n  │\n  ▼\n┌────┐\n│ s2 │\n└────┘"
    let narrow = (render $source 26)
    assert equal $narrow $expected
    assert_card_fits $narrow 26
    let wide = (render $source 80)
    assert str contains $wide "averylongnotetextthatwillnotfit"
    assert_card_fits $wide 80
}

# A band holding two states where only one carries a note keeps the other state's
# pinned three-row box: the note row takes the row under its own state, and the
# tallied band pushes the next band's connector down without moving the boxes. The
# note is the state's last band row, so the junction the transition leaves by stands
# against it and the vertical resumes under the annotation.
def test_state_note_in_a_shared_band [] {
    let source = "stateDiagram-v2\n  s1 --> s2\n  s3 --> s2\n  note right of s1 : busy"
    let expected = "┌────┐        ┌────┐\n│ s1 │        │ s3 │\n└────┘        └────┘\n note: busy     │\n  ├─────────────┘\n  ▼\n┌────┐\n│ s2 │\n└────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A note text rides the same budget the labels do: one ladder value cuts the state's
# label and its note to the same run, so a narrow card spends neither more than the
# other. Both end with `…`, and the box shrinks with its label.
def test_state_note_text_rides_the_ladder_budget [] {
    let source = "stateDiagram-v2\n  averyverylongstatename --> next\n  note right of averyverylongstatename : averyverylongnotetext"
    let expected = "┌───────────────┐\n│ averyverylon… │\n└───────────────┘\n note: averyverylon…\n       │\n       ▼\n┌──────┐\n│ next │\n└──────┘"
    let card = (render $source 20)
    assert equal $card $expected
    assert_card_fits $card 20
}

# A note naming an id no line declares draws as a free note row at the foot of the
# card, below the last band: it declares no box, so the block reads the ids it
# always read and the note stands on its own.
def test_state_note_for_an_undeclared_id_draws_below_the_band [] {
    let source = "stateDiagram-v2\n  s1 --> s2\n  note left of ghost : lost"
    let expected = "┌────┐\n│ s1 │\n└────┘\n  │\n  ▼\n┌────┐\n│ s2 │\n└────┘\n note: lost"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A note on a bar's state takes the rows AFTER the bar run, never the bar's own row:
# the bar slot is one row of `═`/`╪` tall plus one row per note, so the note plate's
# base sits at the foot of the run and leaves the ink whole.
def test_state_note_on_a_fork_bar_stays_under_it [] {
    let source = "stateDiagram-v2\n  state f <<fork>>\n  f --> a\n  note right of f : fanout"
    let expected = "══╪══\n note: fanout\n  │\n  ▼\n┌───┐\n│ a │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A turned rail descends past a noted band on its own column: the descent stands
# clear of the note text, so no rail ink lands on a letter, and the note keeps its
# row. The card pins both sides of that geometry at once — the note row's cells and
# the column the turn picks.
def test_state_note_and_a_turned_rail_keep_their_cells [] {
    let source = "stateDiagram-v2\n  [*] --> A\n  [*] --> N\n  A --> Z\n  N --> M\n  M --> Z\n  note right of N : middle"
    let expected = "┌───┐\n│ ● │\n└───┘\n  ├──────┐\n  ▼      ▼\n┌───┐  ┌───┐\n│ A │─┐│ N │\n└───┘ │└───┘\n      │ note: middle\n    │ │\n    ▼ │\n┌───┐ │\n│ M │ │\n└───┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ Z │◀┼───────────────┐\n└───┘ │               │\n      └───────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A connector descends through the rows a noted band leaves between its boxes and the
# elbow, and one of those rows is the note's. The note is not the connector's to cut:
# the chain drop comes back along the target's wall to the cell the band left blank,
# so the note keeps every cell of its row and the descent stands beside its text.
def test_state_note_keeps_its_row_under_a_connector [] {
    let source = "stateDiagram-v2\n  [*] --> A\n  [*] --> N\n  A --> Z\n  N --> M\n  M --> Z\n  note right of A : aaaaaaaaaaaaaaaa"
    let expected = "┌───┐\n│ ● │\n└───┘\n  ├─────────────────────────┐\n  ▼                         ▼\n┌───┐                     ┌───┐\n│ A │────────────────────┐│ N │\n└───┘                    │└───┘\n│note: aaaaaaaaaaaaaaaa  │\n│                        │\n▼                        │\n┌───┐                    │\n│ M │                    │\n└───┘                    │\n  │                      │\n  ▼                      │\n┌───┐                    │\n│ Z │◀───────────────────┼──────┐\n└───┘                    │      │\n                         └──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
