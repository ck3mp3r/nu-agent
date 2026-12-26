# The er family's cases: entity boxes carrying attribute rows, the crow's-foot
# relation ends drawn as two-cell pairs at the channel depth the er card passes, and
# the relation labels. This file is sourced into `test/render.nu` after the plugin
# itself, so every case here sees the same renderer and the same helpers. Run the
# suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.
use ../../er.nu [parse_er]
use ../../rows-lr.nu *

# An entity with an attribute block draws its box with one row per attribute as
# written, the key tags part of the row; the relation turns in the channel, its run
# standing under the elbow, and the target's pair at the Order wall.
def test_er_entity_attribute_rows [] {
    let source = "erDiagram\n CUSTOMER {\n  int customerId PK\n  string name\n }\n ORDER {\n  int orderId PK\n }\n CUSTOMER ||--o{ ORDER : places"
    let expected = "┌───────────────────┐\n│ CUSTOMER          │\n│ int customerId PK │\n│    string name    │\n└─────────┬─────────┘\n        ┌─┘\n        │\n        o\n        ⌄ places\n┌────────────────┐\n│ ORDER          │\n│ int orderId PK │\n└────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A relation between two bare mentions declares both boxes with no rows. The bar pair
# and the bar-then-circle pair stand in the four channel cells.
def test_er_bare_mentions_and_bar_circle_ends [] {
    let bars = "erDiagram\n A ||--|| B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  ━\n  ━\n┌───┐\n│ B │\n└───┘"
    assert equal (render $bars 80) $expected
    let circles = "erDiagram\n A |o--o| B"
    let paired = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  o\n  o\n  ━\n┌───┐\n│ B │\n└───┘"
    assert equal (render $circles 80) $paired
}

# The crow's-foot end draws its pair at each side: `}o` the foot then the circle and
# `}|` the foot then the bar, each read from its own box.
def test_er_crow_foot_ends_both_directions [] {
    let source = "erDiagram\n A }o--o{ B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ⌄\n  o\n  o\n  ⌄\n┌───┐\n│ B │\n└───┘"
    assert equal (render $source 80) $expected
    let ones = "erDiagram\n A }|--|{ B"
    let barred = "┌───┐\n│ A │\n└─┬─┘\n  ⌄\n  ━\n  ━\n  ⌄\n┌───┐\n│ B │\n└───┘"
    assert equal (render $ones 80) $barred
}

# Both ends stand in one card: the bar pair at the source entity and the
# foot-then-circle pair at the target entity, in TB and in LR at the er channel — the
# landed example's relation reads `┃┃` and `<o` across its horizontal run.
def test_er_both_ends_in_one_card_tb_and_lr [] {
    let source = "erDiagram\n A ||--o{ B : r"
    let down = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  o\n  ⌄ r\n┌───┐\n│ B │\n└───┘"
    assert equal (render $source 80) $down
    let graph = ((parse_er $source) | to json --raw | from json)
    let across = "┌───┐ r  ┌───┐\n│ A │┃┃o<│ B │\n└───┘    └───┘"
    assert equal ((flow_rows_lr $graph false 4) | str join "\n") $across
    let example = (parse_er "erDiagram\n Customer ||--o{ Order : places" | to json --raw | from json)
    let parted = "┌──────────┐ places ┌───────┐\n│ Customer │┃┃────o<│ Order │\n└──────────┘        └───────┘"
    assert equal ((flow_rows_lr $example false 4) | str join "\n") $parted
}

# A dotted relation stands with its pairs over the run, and its label rides the head
# row.
def test_er_dotted_relation_with_label [] {
    let source = "erDiagram\n A ||..o{ B : joins"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  o\n  ⌄ joins\n┌───┐\n│ B │\n└───┘"
    assert equal (render $source 80) $expected
}

# A relation with no `: label` accepts and draws no label.
def test_er_relation_without_label [] {
    let source = "erDiagram\n A ||--o{ B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ━\n  ━\n  o\n  ⌄\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A chain of three relations layers the entities in order, each relation labelled and
# the last one dotted, the channel run standing between the turns and the heads.
def test_er_three_entity_chain [] {
    let source = "erDiagram\n CUSTOMER ||--o{ ORDER : places\n ORDER ||--|{ LINE : contains\n LINE }|..|{ PRODUCT : refers"
    let expected = "┌──────────┐\n│ CUSTOMER │\n└────┬─────┘\n    ┌┘\n    │\n    o\n    ⌄ places\n┌───────┐\n│ ORDER │\n└───┬───┘\n   ┌┘\n   │\n   ━\n   ⌄ contains\n┌──────┐\n│ LINE │\n└──┬───┘\n   └┄┐\n     ┆\n     ━\n     ⌄ refers\n┌─────────┐\n│ PRODUCT │\n└─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A brace the block never closes rejects naming the statement that opened the block.
def test_er_unmatched_brace_rejects [] {
    let source = "erDiagram\n A {\n  int id"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: erDiagram\n  line 2: A {\n  why: entity block never closed"
    let stray = "erDiagram\n }"
    assert equal (rejection_of $stray) "cannot render: erDiagram\n  line 2: }\n  why: no entity block to close"
}

# An end token outside the table rejects under the declared family.
def test_er_unknown_end_token_rejects [] {
    let source = "erDiagram\n A ||-->< B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: erDiagram\n  line 2: A ||-->< B\n  why: not a recognizable erDiagram statement"
}

# An attribute line of fewer than two tokens names no type and no name.
def test_er_attribute_with_one_token_rejects [] {
    let source = "erDiagram\n A {\n  int\n }"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: erDiagram\n  line 3: int\n  why: an attribute names a type and a name"
}

# A relation whose two ends name the same entity rejects naming its statement and its
# physical line: a self-relation is never drawn.
def test_er_self_relation_rejects [] {
    let source = "erDiagram\n CUSTOMER ||--o{ CUSTOMER : self"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: erDiagram\n  line 2: CUSTOMER ||--o{ CUSTOMER : self\n  why: the edge connects CUSTOMER to itself"
}

# The tool call accepts the er header and answers the render record.
def test_render_mermaid_accepts_the_er_header [] {
    let source = "erDiagram\n CUSTOMER ||--o{ ORDER : places"
    assert equal (render_mermaid $source) { result: "rendered" }
}
