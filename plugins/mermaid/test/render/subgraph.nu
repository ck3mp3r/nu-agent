# The flowchart family's container cases: a block's `subgraph` scopes nest to
# any depth, their members ride the columns or bands inside a titled wall box, and
# an edge that leaves a scope anchors at the wall it crosses — never through it.

# A container draws as a titled wall box beside the flow it shares: `end` closes
# the empty one, and the outer chain keeps its own cards.
def test_flowchart_subgraph_renders [] {
    let source = "graph TD\n  subgraph X\n  end\n  A --> B"
    let expected = "┌───┐  ┌─ X ─┐\n│ A │  └─────┘\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A member's edge to an outside node anchors at the container's wall, and the
# label that trails the inner edge keeps its text beside the inner head. The
# styling lines are accepted and ignored: the card reads the same without them.
def test_flowchart_subgraph_members_tb [] {
    let source = "flowchart TB\n  X --> C\n  subgraph S [Team]\n    C -->|lift| B\n  end\n  classDef hot fill:#f00\n  style S fill:#f00"
    let expected = "┌───┐\n│ X │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ C │\n└─┬─┘\n  └─┐\n    ▼ lift\n┌─ Team ─┐\n│ ┌───┐  │\n│ │ B │  │\n│ └───┘  │\n└────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let plain = (render "flowchart TB\n  X --> C\n  subgraph S [Team]\n    C -->|lift| B\n  end" 80)
    assert equal $card $plain
}

# An edge that names a container id joins the box's wall, and a container may
# meet another container's wall the same way.
def test_flowchart_subgraph_id_edges_tb [] {
    let source = "flowchart TB\n  subgraph S1\n    A\n  end\n  subgraph S2\n    B\n  end\n  E --> S1\n  S1 --> S2"
    let expected = "┌───┐\n│ E │\n└─┬─┘\n  └─┐\n    ▼\n┌─ S1 ──┐\n│ ┌───┐ │\n│ │ A │ │\n│ └───┘ │\n└───┬───┘\n    │\n    ▼\n┌─ S2 ──┐\n│ ┌───┐ │\n│ │ B │ │\n│ └───┘ │\n└───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same wall read on a solid edge: the carved `┬` sits on the border's lower
# edge, so the elbow row's `┘` stem meets the joint and the exit reads as one line.
def test_flowchart_subgraph_exit_solid_binds [] {
    let source = "flowchart TB\n  subgraph S\n    A --> B\n  end\n  S --> C"
    let expected = "┌─ S ───┐\n│ ┌───┐ │\n│ │ A │ │\n│ └─┬─┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ B │ │\n│ └───┘ │\n└───┬───┘\n  ┌─┘\n  ▼\n┌───┐\n│ C │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Containers nest to any depth, each level's card drawn at its own budget: the
# innermost label is cut with `…` so every line stays inside the width. The same
# source drawn at twice the width keeps its labels whole and still fits.
def test_flowchart_subgraph_nested_tb [] {
    let source = "flowchart TB\n  subgraph Outer\n    X --> Y\n    subgraph Inner [Deep]\n      Y --> Z[LongLabel]\n    end\n  end\n  W --> X"
    let expected = "┌───┐\n│ W │\n└─┬─┘\n  └──────┐\n         ▼\n┌─ Outer ──────────┐\n│ ┌───┐            │\n│ │ X │            │\n│ └─┬─┘            │\n│   │              │\n│   ▼              │\n│ ┌───┐            │\n│ │ Y │            │\n│ └─┬─┘            │\n│   └────┐         │\n│        ▼         │\n│ ┌─ Deep ───────┐ │\n│ │ ┌──────────┐ │ │\n│ │ │ LongLab… │ │ │\n│ │ └──────────┘ │ │\n│ └──────────────┘ │\n└──────────────────┘"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
    assert_card_fits (render $source 48) 48
}

# A `direction` line inside a container turns that container's own flow: its
# members lay out left to right inside a wall the block flows top to bottom.
def test_flowchart_subgraph_direction_tb [] {
    let source = "flowchart TB\n  X --> A\n  subgraph S\n    direction LR\n    A --> B\n    B --> A2\n  end"
    let expected = "┌───┐\n│ X │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ A │\n└─┬─┘\n  └─────┐\n        ▼\n┌─ S ───────────┐\n│ ┌───┐  ┌────┐ │\n│ │ B │─▶│ A2 │ │\n│ └───┘  └────┘ │\n└───────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A container's title rides its top wall, so it is cut to the level's budget
# before the box is sized: a title longer than the card still names the container
# without ever drawing past the width. A quoted header names the same title.
def test_flowchart_subgraph_long_title_tb [] {
    let source = "flowchart TB\n  subgraph S [Averylongtitleindeed]\n  end"
    let expected = "┌─ Averylongtitleind… ─┐\n└──────────────────────┘"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
    let quoted = (render "flowchart TB\n  subgraph S [\"Averylongtitleindeed\"]\n  end" 24)
    assert equal $quoted $expected
}

# A container whose inner flow runs left to right takes the standing horizontal
# ladder: the card shrinks its gutter, then turns vertical, so its members never
# widen the wall past the budget the level gave it.
def test_flowchart_subgraph_lr_inner_tb [] {
    let source = "flowchart TB\n  subgraph S\n    direction LR\n    A --> BBBBBBBBBBBB\n  end"
    let expected = "┌─ S ──────────────┐\n│ ┌───┐            │\n│ │ A │            │\n│ └─┬─┘            │\n│   └────┐         │\n│        ▼         │\n│ ┌──────────────┐ │\n│ │ BBBBBBBBBBBB │ │\n│ └──────────────┘ │\n└──────────────────┘"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# A member-to-member edge restated outside its container draws inside that
# container's wall: the statement is routed to the scope that owns both of its
# ends, so the picture matches the block that declared the edge inside.
def test_flowchart_subgraph_restated_edge_tb [] {
    let source = "flowchart TB\n  subgraph S\n    A\n    B\n  end\n  A --> B"
    let expected = "┌─ S ───┐\n│ ┌───┐ │\n│ │ A │ │\n│ └─┬─┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ B │ │\n│ └───┘ │\n└───────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# An edge stated inside one container whose two ends belong to two different
# containers draws at their common scope, wall to wall: no line crosses either
# container's chrome, and the edge is never silently dropped.
def test_flowchart_subgraph_sibling_edge_tb [] {
    let source = "flowchart TB\n  subgraph S2\n    B\n  end\n  subgraph S1\n    A --> B\n  end"
    let expected = "┌─ S1 ──┐\n│ ┌───┐ │\n│ │ A │ │\n│ └───┘ │\n└───┬───┘\n    │\n    ▼\n┌─ S2 ──┐\n│ ┌───┐ │\n│ │ B │ │\n│ └───┘ │\n└───────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A member-to-member edge restated in a sibling draws inside the container that
# owns both ends, the same way a restatement at the root does.
def test_flowchart_subgraph_sibling_restated_edge_tb [] {
    let source = "flowchart TB\n  subgraph S2\n    B\n    C\n  end\n  subgraph S1\n    B --> C\n  end"
    let expected = "┌─ S2 ──┐  ┌─ S1 ─┐\n│ ┌───┐ │  └──────┘\n│ │ B │ │\n│ └─┬─┘ │\n│   │   │\n│   ▼   │\n│ ┌───┐ │\n│ │ C │ │\n│ └───┘ │\n└───────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A rank-skipping edge restated inside a descended container draws one channel in
# the card that owns both ends: the edge is spent where it is drawn, so no
# enclosing pass appends it a second time. Its descent meets its own return run on
# the target's row, and the cell reads as the junction of the two rather than as a
# dash under which the descent disappears.
def test_flowchart_subgraph_descendant_restated_edge_tb [] {
    let source = "flowchart TB\n  subgraph C\n    X --> Z\n    Z --> Y\n    subgraph G\n      X --> Y\n    end\n  end"
    let expected = "┌─ C ──────────────┐\n│ ┌───┐  ┌─ G ─┐   │\n│ │ X │─┐└─────┘   │\n│ └─┬─┘ │          │\n│   │   │          │\n│   ▼   │          │\n│ ┌───┐ │          │\n│ │ Z │ │          │\n│ └─┬─┘ │          │\n│   │   │          │\n│   ▼   │          │\n│ ┌───┐ │          │\n│ │ Y │◀┼────────┐ │\n│ └───┘ │        │ │\n│       └────────┘ │\n└──────────────────┘"
    let card = (render $source 60)
    assert equal $card $expected
    assert_card_fits $card 60
}

# An edge that names a container id resolves to that container's wall from any
# scope: a container id is never claimed as a plain member, so its box is drawn
# once and the edge anchors beside it.
def test_flowchart_subgraph_container_id_edge_tb [] {
    let source = "flowchart TB\n  subgraph S2\n    X --> S1\n  end\n  subgraph S1\n    A\n  end"
    let expected = "┌─ S2 ──┐\n│ ┌───┐ │\n│ │ X │ │\n│ └───┘ │\n└───┬───┘\n    │\n    ▼\n┌─ S1 ──┐\n│ ┌───┐ │\n│ │ A │ │\n│ └───┘ │\n└───────┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A container's card is re-baked as the enclosing level shrinks its budget: a band
# that does not fit at the baked size still reaches the width it was given, with
# the inner labels cut by the standing ladder.
def test_flowchart_subgraph_root_band_fit_tb [] {
    let source = "flowchart TB\n  A --> B\n  subgraph S\n    X[AAAAAAAAAAAAAA] --> Y[AAAAAAAAAAAAAA]\n  end"
    let expected = "┌───┐  ┌─ S ───────────┐\n│ A │  │ ┌───────────┐ │\n└─┬─┘  │ │ AAAAAAAA… │ │\n  │    │ └─────┬─────┘ │\n  │    │       │       │\n  │    │       ▼       │\n  │    │ ┌───────────┐ │\n  │    │ │ AAAAAAAA… │ │\n  │    │ └───────────┘ │\n  │    └───────────────┘\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# A container slot in a horizontal block is one slot of its column: the wall box
# around the card its members laid out at the column's own width, with the edges
# that reach it anchored in the gutter beside the wall. The styling lines stay
# accepted and ignored, so the card is the same one drawn without them.
def test_flowchart_subgraph_members_lr [] {
    let source = "graph LR\n  X --> C\n  subgraph S [Team]\n    C -->|lift| B\n  end\n  classDef hot fill:#f00\n  style S fill:#f00"
    let expected = "                  ┌─ Team ─┐\n┌───┐  ┌───┐ lift │ ┌───┐  │\n│ X │─▶│ C │─────▶│ │ B │  │\n└───┘  └───┘      │ └───┘  │\n                  └────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let plain = (render "graph LR\n  X --> C\n  subgraph S [Team]\n    C -->|lift| B\n  end" 80)
    assert equal $card $plain
    assert_card_fits (render "graph RL\n  X --> C\n  subgraph S [Team]\n    C -->|lift| B\n  end" 80) 80
    assert_card_fits (render "graph BT\n  X --> C\n  subgraph S [Team]\n    C -->|lift| B\n  end" 80) 80
}

# Containers nest to any depth in a horizontal block too: every level's slot wraps
# the card the level below drew, at the budget the enclosing width leaves it. At a
# narrow width the deepest label is cut with `…`, so every line still fits; at a
# wide one the same block keeps its labels whole and both walls nest sideways.
def test_flowchart_subgraph_nested_lr [] {
    let source = "graph LR\n  subgraph Outer\n    X --> Y\n    subgraph Inner [Deep]\n      Y --> Z[LongLabel]\n    end\n  end\n  W --> X"
    let expected = "┌───┐\n│ W │\n└─┬─┘\n  └──────┐\n         ▼\n┌─ Outer ──────────┐\n│ ┌───┐            │\n│ │ X │            │\n│ └─┬─┘            │\n│   │              │\n│   ▼              │\n│ ┌───┐            │\n│ │ Y │            │\n│ └─┬─┘            │\n│   └────┐         │\n│        ▼         │\n│ ┌─ Deep ───────┐ │\n│ │ ┌──────────┐ │ │\n│ │ │ LongLab… │ │ │\n│ │ └──────────┘ │ │\n│ └──────────────┘ │\n└──────────────────┘"
    let narrow = (render $source 24)
    assert equal $narrow $expected
    assert_card_fits $narrow 24
    let wide = "       ┌─ Outer ─────────────────────────┐\n       │               ┌─ Deep ────────┐ │\n┌───┐  │ ┌───┐  ┌───┐  │ ┌───────────┐ │ │\n│ W │─▶│ │ X │─▶│ Y │─▶│ │ LongLabel │ │ │\n└───┘  │ └───┘  └───┘  │ └───────────┘ │ │\n       │               └───────────────┘ │\n       └─────────────────────────────────┘"
    assert equal (render $source 48) $wide
    assert_card_fits $wide 48
    assert_card_fits (render ($source | str replace "graph LR" "graph RL") 48) 48
    assert_card_fits (render ($source | str replace "graph LR" "flowchart BT") 48) 48
}

# A `direction` line inside an LR block's container turns that container's own
# flow: its members lay out top to bottom inside a slot the block flows left to
# right, and the boundary edge still anchors beside the wall.
def test_flowchart_subgraph_direction_lr [] {
    let source = "graph LR\n  X --> A\n  subgraph S\n    direction TB\n    A --> B\n    B --> A2\n  end"
    let expected = "              ┌─ S ────┐\n              │ ┌───┐  │\n              │ │ B │  │\n┌───┐  ┌───┐  │ └─┬─┘  │\n│ X │─▶│ A │┐ │   │    │\n└───┘  └───┘└▶│   ▼    │\n              │ ┌────┐ │\n              │ │ A2 │ │\n              │ └────┘ │\n              └────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    assert_card_fits (render ($source | str replace "graph LR" "graph RL") 80) 80
    assert_card_fits (render ($source | str replace "graph LR" "flowchart BT") 80) 80
}

# A container that turns the flow inside it holds a nested container like any
# other: each level draws its own wall box and hands the level inside its own
# budget.
def test_flowchart_subgraph_turned_nesting_tb [] {
    let source = "flowchart TB\n  subgraph S\n    direction LR\n    subgraph T\n      A\n    end\n  end"
    let expected = "┌─ S ───────┐\n│ ┌─ T ───┐ │\n│ │ ┌───┐ │ │\n│ │ │ A │ │ │\n│ │ └───┘ │ │\n│ └───────┘ │\n└───────────┘"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# A container card near the narrow-width floor. A wall is sized
# `max(inner + 4, title + 6)`, so a block one cell narrower than that card still
# draws the box the wall needs: at width 8 the card stands 9 cells wide and the
# clip holds every line to eight, so the wall's right border is the cell the card
# spends. That floor is a documented limitation of the span rule, pinned here
# exactly as it stands, so a later change to the box's width is a failing case
# rather than a silent widening.
def test_flowchart_subgraph_narrow_width_floor_tb [] {
    let source = "flowchart TB\n  subgraph S [Team]\n    A --> B\n  end"
    let expected = "┌─ … ───\n│ ┌───┐\n│ │ A │\n│ └─┬─┘\n│   │\n│   ▼\n│ ┌───┐\n│ │ B │\n│ └───┘\n└───────"
    let card = (render $source 8)
    assert equal $card $expected
    assert_card_fits $card 8
}

# The container grammar's rejections keep the family's discipline: one line the
# subset does not accept prints the whole block as it arrived.
def test_flowchart_subgraph_unsupported_falls_back [] {
    let marker = "mermaid: unrendered — source follows"
    let sources = [
        "flowchart TB\n  subgraph S\n    A --> B"
        "flowchart TB\n  A --> B\n  end"
        "flowchart TB\n  subgraph S\n    direction XX\n    A\n  end"
        "flowchart TB\n  A --> B\n  direction LR"
        "flowchart TB\n  subgraph S\n    A\n  end\n  subgraph S\n    B\n  end"
        "flowchart TB\n  A\n  subgraph A\n    C\n  end"
        "stateDiagram-v2\n  subgraph S\n    A --> B\n  end"
    ]
    for source in $sources {
        assert equal ((render $source 80) | lines | first) $marker
    }
}
