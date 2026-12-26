# The class family's cases: class boxes carrying member rows, the relation separators
# with their end glyphs, cardinalities folded into the edge label, and the two note
# forms. This file is sourced into `test/render.nu` after the plugin itself, so every
# case here sees the same renderer and the same helpers. Run the suite from its entry
# file: `nu plugins/nu/mermaid/test/render.nu`.

# A class body draws the title row and one row per member as written, a `<<…>>`
# stereotype among them, and a `Foo : member` line appends its own row after them.
def test_class_box_rows_and_stereotype [] {
    let source = "classDiagram\n class Shape {\n  <<interface>>\n  draw()\n }\n Shape <|-- Circle"
    let expected = "┌───────────────┐\n│ Shape         │\n│ <<interface>> │\n│    draw()     │\n└───────┬───────┘\n    ┌───┘\n    │\n┌────────┐\n│ Circle │\n└────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The label its bracket names is the box's title, the body rows come in order, and
# the member lines land after them.
def test_class_label_and_member_lines [] {
    let source = "classDiagram\n class Animal[\"An Animal\"] {\n  +name\n  +age\n }\n Animal : eat()\n Animal <|-- Dog\n Dog : bark()"
    let expected = "┌───────────┐\n│ An Animal │\n│   +name   │\n│   +age    │\n│   eat()   │\n└─────┬─────┘\n    ┌─┘\n    │\n┌────────┐\n│ Dog    │\n│ bark() │\n└────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Every separator of the table draws its ends. The diamond forms carry the glyph on
# both ends, the arrow forms keep the arrowhead, and the dotted forms draw a dashed
# run. The boxes are bare mentions of the relation.
def test_class_relation_separators [] {
    let head = "┌───┐\n│ A │\n└─┬─┘\n"
    let tail = "┌───┐\n│ B │\n└───┘"
    let cells = [
        ["<|--", "  △\n  │\n"]
        ["--|>", "  │\n  △\n"]
        ["*--", "  ◆\n  ◆\n"]
        ["--*", "  ◆\n  ◆\n"]
        ["o--", "  ◇\n  ◇\n"]
        ["--o", "  ◇\n  ◇\n"]
        ["-->", "  │\n  ▼\n"]
        ["<--", "  ▲\n  │\n"]
        ["..>", "  ┆\n  ▼\n"]
        ["<..", "  ▲\n  ┆\n"]
        ["--", "  │\n  │\n"]
        ["..", "  ┆\n  ┆\n"]
    ]
    for row in $cells {
        let source = "classDiagram\n A " + ($row | get 0) + " B"
        assert equal (render $source 80) ($head + ($row | get 1) + $tail)
    }
}

# The two cardinality strings fold into the edge label joined by `·`, and a written
# label stands after the fold.
def test_class_cardinalities_fold_into_the_label [] {
    let plain = "classDiagram\n A \"1\" --> \"0..*\" B"
    let folded = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼ 1 · 0..*\n┌───┐\n│ B │\n└───┘"
    assert equal (render $plain 80) $folded
    let written = "classDiagram\n Customer \"1\" --> \"0..*\" Order : places"
    let labelled = "┌──────────┐\n│ Customer │\n└────┬─────┘\n    ┌┘\n    ▼ 1 · 0..* places\n┌───────┐\n│ Order │\n└───────┘"
    assert equal (render $written 80) $labelled
}

# `note for Foo` draws under its box and a floating note draws at the card's foot,
# the way the state notes do.
def test_class_notes_attach_and_float [] {
    let source = "classDiagram\n class Foo\n note for Foo \"a note\"\n note \"free text\""
    let expected = "┌─────┐\n│ Foo │\n└─────┘\n note: a note\n note: free text"
    assert equal (render $source 80) $expected
}

# The `-v2` header reads the same block, and a `direction` line inside is accepted and
# ignored: the layout layers by the relations.
def test_class_v2_header_and_direction_ignored [] {
    let plain = (render "classDiagram\n A --> B" 80)
    assert equal (render "classDiagram-v2\n direction LR\n A --> B" 80) $plain
    assert equal (render_mermaid "classDiagram-v2\n direction LR\n A --> B") { result: "rendered" }
}

# A class body left open rejects naming the statement that opened it and its line.
def test_class_unclosed_body_rejects [] {
    let source = "classDiagram\n class Foo {\n  +attr"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: classDiagram\n  line 2: class Foo {\n  why: class body never closed"
    let stray = "classDiagram\n }"
    assert equal (rejection_of $stray) "cannot render: classDiagram\n  line 2: }\n  why: no class body to close"
}

# A member line outside a class body rejects under the declared family: a bare row
# names no class to hang on.
def test_class_member_line_outside_a_class_rejects [] {
    let source = "classDiagram\n +attr"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: classDiagram\n  line 2: +attr\n  why: not a recognizable classDiagram statement"
}

# A relation separator outside the table rejects under the declared family.
def test_class_unknown_separator_rejects [] {
    let source = "classDiagram\n A ~> B"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: classDiagram\n  line 2: A ~> B\n  why: not a recognizable classDiagram statement"
}

# The tool call accepts the class header and answers the render record.
def test_render_mermaid_accepts_the_class_header [] {
    let source = "classDiagram\n class Shape {\n  <<interface>>\n  draw()\n }\n Shape <|-- Circle"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# A namespace draws the container walls and title the flowchart tree draws, with the
# classes and the relation between them inside the walls.
def test_class_namespace_walls_hold_classes_and_relation [] {
    let source = "classDiagram\n namespace Shapes {\n  class Circle\n  class Square\n  Circle --> Square : touches\n }"
    let expected = "┌─ Shapes ──────┐\n│ ┌────────┐    │\n│ │ Circle │    │\n│ └───┬────┘    │\n│     │         │\n│     ▼ touches │\n│ ┌────────┐    │\n│ │ Square │    │\n│ └────────┘    │\n└───────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A namespace nests inside another, and a relation from a class outside to one inside
# anchors at the inner namespace's wall.
def test_class_nested_namespace_walls [] {
    let source = "classDiagram\n namespace Outer {\n  namespace Inner {\n   class Deep {\n    +value\n   }\n  }\n  class Near\n  Near --> Deep\n }"
    let expected = "┌─ Outer ────────┐\n│ ┌──────┐       │\n│ │ Near │       │\n│ └──┬───┘       │\n│    └──┐        │\n│       ▼        │\n│ ┌─ Inner ────┐ │\n│ │ ┌────────┐ │ │\n│ │ │ Deep   │ │ │\n│ │ │ +value │ │ │\n│ │ └────────┘ │ │\n│ └────────────┘ │\n└────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Generic text rides the title and the member rows as written: `List~int~` keeps its
# tildes on the box title and `+get~T~()` on the row, and a relation names the same id.
def test_class_generic_title_and_member_rows [] {
    let source = "classDiagram\n class List~int~ {\n  +get~T~()\n  +add~T~()\n }\n List~int~ <|-- MyList"
    let expected = "┌───────────┐\n│ List~int~ │\n│ +get~T~() │\n│ +add~T~() │\n└─────┬─────┘\n    ┌─┘\n    │\n┌────────┐\n│ MyList │\n└────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A namespace member that is no class statement rejects naming its line and the why,
# and a namespace the block never closes rejects naming the opener.
def test_class_namespace_rejects [] {
    let member = "classDiagram\n namespace Ns {\n  widget x\n }"
    assert error { render_mermaid $member }
    assert equal (rejection_of $member) "cannot render: classDiagram\n  line 3: widget x\n  why: not a recognizable classDiagram statement"
    let open = "classDiagram\n namespace Ns {\n  class A"
    assert equal (rejection_of $open) "cannot render: classDiagram\n  line 2: namespace Ns {\n  why: namespace never closed"
}

# A relation whose two ends name the same class rejects naming its statement and its
# physical line: a self-relation is never drawn.
def test_class_self_relation_rejects [] {
    let source = "classDiagram\n A --> A"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: classDiagram\n  line 2: A --> A\n  why: the edge connects A to itself"
}

# A note for a class inside a namespace draws inside the walls, under its box, at any
# depth; a floating note names no box and stays at the card's foot outside them.
def test_class_namespace_note_draws_inside_the_walls [] {
    let source = "classDiagram\n namespace Shapes {\n  class Circle\n  note for Circle \"a note\"\n }"
    let expected = "┌─ Shapes ──────┐\n│ ┌────────┐    │\n│ │ Circle │    │\n│ └────────┘    │\n│  note: a note │\n└───────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let nested = "classDiagram\n namespace Outer {\n  namespace Inner {\n   class Deep\n   note for Deep \"deep note\"\n  }\n }"
    let inside = "┌─ Outer ──────────────┐\n│ ┌─ Inner ──────────┐ │\n│ │ ┌──────┐         │ │\n│ │ │ Deep │         │ │\n│ │ └──────┘         │ │\n│ │  note: deep note │ │\n│ └──────────────────┘ │\n└──────────────────────┘"
    assert equal (render $nested 80) $inside
    let floating = "classDiagram\n namespace Ns {\n  class A\n  note \"floating\"\n }"
    let foot = "┌─ Ns ──┐\n│ ┌───┐ │\n│ │ A │ │\n│ └───┘ │\n└───────┘\n note: floating"
    assert equal (render $floating 80) $foot
}
