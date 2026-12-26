# The block family's cases: an author-placed box grid, its spans, its composites,
# its `space` cells and its straight connectors. This file is sourced into
# `test/render.nu` after the plugin itself, so every case here sees the same
# renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# The `columns 3` example with spans: `a` takes the first band, `b:2` the two bands
# left in the row, and `c:2` and `d` wrap onto the next row, the second band of
# `c` widened by the span the bands below it leave.
def test_block_columns_three_with_spans [] {
    let source = "block\n columns 3\n a[\"A\"] b:2 c:2 d"
    let expected = "┌───┐  ┌─────┐\n│ A │  │ b   │\n└───┘  └─────┘\n\n┌─────┐  ┌───┐\n│ c   │  │ d │\n└─────┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A composite draws its children inside its own `columns` grid, the walls of the
# flowchart's containers around them, and takes its own span at its parent's grid.
def test_block_nested_composite_keeps_its_walls [] {
    let source = "block\n columns 2\n block:outer\n  columns 2\n  x\n  y\n end\n z"
    let expected = "┌─ outer ──────┐  ┌───┐\n│ ┌───┐  ┌───┐ │  │ z │\n│ │ x │  │ y │ │  └───┘\n│ └───┘  └───┘ │\n└──────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let spanned = "block\n columns 3\n block:outer:2\n  x\n  y\n  w\n end\n z"
    let wide = "┌─ outer ─────────────┐  ┌───┐\n│ ┌───┐  ┌───┐  ┌───┐ │  │ z │\n│ │ x │  │ y │  │ w │ │  └───┘\n│ └───┘  └───┘  └───┘ │\n└─────────────────────┘"
    assert equal (render $spanned 80) $wide
}

# A `space` holds its cell open: the band it stands in draws nothing, and the
# blocks either side keep the bands the grid gave them.
def test_block_space_cell_draws_nothing [] {
    let source = "block\n columns 3\n a space b"
    let expected = "┌───┐       ┌───┐\n│ a │       │ b │\n└───┘       └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A connector between boxes that share a row runs straight across the gutter, its
# head at the declared end; one between boxes that share a column runs down the
# gap rows and heads into the box below.
def test_block_aligned_connectors [] {
    let across = "block\n columns 2\n a\n b\n a --> b"
    let expected = "┌───┐  ┌───┐\n│ a │─▶│ b │\n└───┘  └───┘"
    assert equal (render $across 80) $expected
    let down = "block\n columns 2\n a\n b\n c\n a --> c"
    let dropped = "┌───┐  ┌───┐\n│ a │  │ b │\n└─┬─┘  └───┘\n  ▼\n┌───┐\n│ c │\n└───┘"
    assert equal (render $down 80) $dropped
}

# A connector whose boxes share neither a row nor a column draws a one-bend elbow: the
# run leaves the source box's bottom border at its centre, turns in the gap row above
# the target box, runs across and heads into the target's border.
def test_block_diagonal_connector_draws_elbow [] {
    let source = "block\n columns 3\n a\n b\n c\n d\n e\n a --> e"
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ a │  │ b │  │ c │\n└─┬─┘  └───┘  └───┘\n  └──────▼\n┌───┐  ┌───┐\n│ d │  │ e │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same elbow read upward: the run leaves the source box's top border, turns in
# the gap row under the target box and heads up into it.
def test_block_diagonal_connector_reads_upward [] {
    let source = "block\n columns 2\n a\n b\n c\n d\n d --> a"
    let expected = "┌───┐  ┌───┐\n│ a │  │ b │\n└───┘  └───┘\n  ▲──────┐\n┌───┐  ┌─┴─┐\n│ c │  │ d │\n└───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An elbow from a spanned box leaves from that box's own centre and lands on the
# target box's centre, however wide either box is.
def test_block_diagonal_connector_across_a_spanned_box [] {
    let source = "block\n columns 3\n a:2 b\n c d e\n a --> e"
    let expected = "┌──────────┐  ┌───┐\n│ a        │  │ b │\n└────┬─────┘  └───┘\n     └──────────▼\n┌───┐  ┌───┐  ┌───┐\n│ c │  │ d │  │ e │\n└───┘  └───┘  └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A block whose first block stands before any `columns` line rejects naming that
# statement and its physical line.
def test_block_missing_columns_rejects [] {
    let source = "block\n a\n b"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: block\n  line 2: a\n  why: columns is not declared"
}

# `columns auto` asks for a balance this renderer does not compute.
def test_block_columns_auto_rejects [] {
    let source = "block\n columns auto\n a"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: block\n  line 2: columns auto\n  why: the auto balance is not supported"
}

# A box connected to itself has no run the grid can draw: the parse rejects it by
# name, and the draw answers the fallback card rather than a crash.
def test_block_self_edge_rejects [] {
    let source = "block\n columns 2\n a\n a --> a"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: block\n  line 4: a --> a\n  why: a box cannot connect to itself"
    let card = (render $source 40)
    assert equal $card (fallback_card $source 40)
    assert_card_fits $card 40
}

# A `columns` count past the most bands a card can hold rejects by name before the
# grid is laid out, so a silly width never reaches the band allocation.
def test_block_columns_too_large_rejects [] {
    let source = "block\n columns 10000000\n a"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: block\n  line 2: columns 10000000\n  why: the columns count is too large"
    let edge = "block\n columns 33\n a"
    assert equal (rejection_of $edge) "cannot render: block\n  line 2: columns 33\n  why: the columns count is too large"
    let widest = "block\n columns 32\n a"
    assert equal (render_mermaid $widest) { result: "rendered" }
    assert equal (render $widest 80) "┌───┐\n│ a │\n└───┘"
}

# A `blockArrow` statement is not a block this renderer draws.
def test_block_arrow_rejects [] {
    let source = "block\n columns 2\n blockArrowId<[\"Label\"]>(right)"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: block\n  line 3: blockArrowId<[\"Label\"]>(right)\n  why: not a recognizable block statement"
}

# The tool call accepts both block headers and answers the render record.
def test_render_mermaid_accepts_the_block_header [] {
    let source = "block\n columns 3\n a[\"A\"] b:2 c:2 d"
    assert equal (render_mermaid $source) { result: "rendered" }
    assert equal (render_mermaid "block-beta\n columns 2\n a b") { result: "rendered" }
}
