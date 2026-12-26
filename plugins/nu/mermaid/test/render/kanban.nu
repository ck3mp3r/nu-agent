# The kanban family's cases: one box per column side by side in declaration order, the
# column name the title row and one row per card under it, with a line's `@{ ... }`
# suffix accepted and drawn as nothing. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# Three columns carrying one, two and three cards stand left to right, each card on its
# own row in authored order.
def test_kanban_three_columns_carry_their_cards [] {
    let source = "kanban\n Todo\n  task1\n Doing\n  task2\n  task3\n Done\n  task4\n  task5\n  task6"
    let expected = "┌───────┐ ┌───────┐ ┌───────┐\n│ Todo  │ │ Doing │ │ Done  │\n│ task1 │ │ task2 │ │ task4 │\n└───────┘ │ task3 │ │ task5 │\n          └───────┘ │ task6 │\n                    └───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A quoted card text draws without its quotes, and `id["Label"]` draws its label.
def test_kanban_quoted_and_labelled_cards [] {
    let source = "kanban\n Todo\n  \"write docs\"\n  t2[\"Review PR\"]"
    let expected = "┌────────────┐\n│ Todo       │\n│ write docs │\n│ Review PR  │\n└────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An `@{ ... }` suffix on a column or a card accepts and draws nothing: the card equals
# the one the same lines without it draw.
def test_kanban_metadata_suffix_draws_nothing [] {
    let bare = "kanban\n Todo\n  task1\n  task2"
    let marked = "kanban\n Todo @{ assigned: \"alice\" }\n  task1 @{ assigned: \"bob\", ticket: \"ABC-1\" }\n  task2 @{ priority: High }"
    assert equal (render $marked 80) (render $bare 80)
}

# A column that carries no card draws its title box alone.
def test_kanban_empty_column [] {
    let source = "kanban\n Todo\n  task1\n Empty\n Done\n  task2"
    let expected = "┌───────┐ ┌───────┐ ┌───────┐\n│ Todo  │ │ Empty │ │ Done  │\n│ task1 │ └───────┘ │ task2 │\n└───────┘           └───────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A long card cuts to the card: its column band shrinks and the text carries the ellipsis.
def test_kanban_long_card_cut_at_width [] {
    let source = "kanban\n Todo\n  a long card text that will not fit\n Done\n  x"
    let expected = "┌───────────────┐ ┌──────┐\n│ Todo          │ │ Done │\n│ a long card … │ │  x   │\n└───────────────┘ └──────┘"
    let card = (render $source 26)
    assert equal $card $expected
    assert_card_fits $card 26
}

# The header reads as the kanban family and answers the render record.
def test_render_mermaid_accepts_the_kanban_header [] {
    let source = "kanban\n Todo\n  task1\n Done\n  task3"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# A card indented past the column's one level rejects naming the line and the card.
def test_kanban_indent_jump_rejects [] {
    let source = "kanban\n Todo\n  task1\n    deep"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: kanban\n  line 4: deep\n  why: the card deep jumps more than one level"
}

# A line that opens a foreign shape's brackets rejects under the family.
def test_kanban_unknown_shape_rejects [] {
    let source = "kanban\n ((circle))"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: kanban\n  line 2: ((circle))\n  why: not a recognizable kanban statement"
}

# A header with no column line declares no column and rejects under the family.
def test_kanban_empty_body_rejects [] {
    let source = "kanban"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: kanban\n  line 1: kanban\n  why: no nodes declared"
}
