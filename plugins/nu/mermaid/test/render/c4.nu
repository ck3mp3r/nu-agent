# The c4 family's cases: the five `C4*` headers, the typed boxes with their label, tech
# and description rows, the boundary containers, and the `Rel` edges with their
# directed forms. This file is sourced into `test/render.nu` after the plugin itself, so
# every case here sees the same renderer and the same helpers. Run the suite from its
# entry file: `nu plugins/nu/mermaid/test/render.nu`.
use ../../c4.nu [parse_c4]

# A C4Context block: a Person and a System carry their label and description rows, a
# `System_Ext` draws the same box, and one `Rel` labels the arrow into its target.
def test_c4_context_person_system_ext_and_rel [] {
    let source = "C4Context\n Person(customer, \"Customer\", \"Needs software\")\n System(saas, \"SaaS\", \"Solves it\")\n System_Ext(bank, \"Bank\", \"External\")\n Rel(customer, saas, \"Uses\")"
    let expected = "┌────────────────┐  ┌──────────┐\n│ customer       │  │ bank     │\n│    Customer    │  │   Bank   │\n│ Needs software │  │ External │\n└───────┬────────┘  └──────────┘\n      ┌─┘\n      ▼ Uses\n┌───────────┐\n│ saas      │\n│   SaaS    │\n│ Solves it │\n└───────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `System_Boundary` draws the container walls and title, its members inside, and a
# boundary nested in it keeps its own walls; a relation between two members draws
# inside them.
def test_c4_nested_system_boundary [] {
    let source = "C4Context\n System_Boundary(outer, \"Outer\") {\n  System(a, \"A\", \"First\")\n  System_Boundary(inner, \"Inner\") {\n   System(b, \"B\", \"Second\")\n  }\n }\n Rel(a, b, \"Talks\")"
    let expected = "┌─ Outer ────────┐\n│ ┌───────┐      │\n│ │ a     │      │\n│ │   A   │      │\n│ │ First │      │\n│ └───┬───┘      │\n│     └─┐        │\n│       ▼ Talks  │\n│ ┌─ Inner ────┐ │\n│ │ ┌────────┐ │ │\n│ │ │ b      │ │ │\n│ │ │   B    │ │ │\n│ │ │ Second │ │ │\n│ │ └────────┘ │ │\n│ └────────────┘ │\n└────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `Container` box carries its label, its tech and its description in that order, and a
# relation into it from outside the boundary anchors at the container's wall. The
# five-argument `Rel` keeps its label and ignores the tech and description after it.
def test_c4_container_tech_row_and_five_arg_rel [] {
    let source = "C4Container\n Person(user, \"User\", \"A user\")\n System_Boundary(sys, \"Banking System\") {\n  Container(api, \"API\", \"NestJS\", \"Handles requests\")\n }\n System_Ext(bank, \"Bank\", \"External bank\")\n Rel(user, api, \"Uses\", \"HTTPS\", \"Calls the API\")"
    let expected = "┌────────┐  ┌───────────────┐\n│ user   │  │ bank          │\n│  User  │  │     Bank      │\n│ A user │  │ External bank │\n└───┬────┘  └───────────────┘\n    └──────┐\n           ▼ Uses\n┌─ Banking System ─────┐\n│ ┌──────────────────┐ │\n│ │ api              │ │\n│ │       API        │ │\n│ │      NestJS      │ │\n│ │ Handles requests │ │\n│ └──────────────────┘ │\n└──────────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A box whose statement leaves the description out keeps that row out, and a `title`
# line is accepted and ignored.
def test_c4_missing_arg_and_title_line [] {
    let source = "C4Context\n title A system\n Person(a, \"A\")"
    let expected = "┌───┐\n│ a │\n│ A │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The five headers all read the same block and answer the render record.
def test_render_mermaid_accepts_the_c4_headers [] {
    for token in [C4Context C4Container C4Component C4Dynamic C4Deployment] {
        let source = $token + "\n System(a, \"A\", \"Does it\")"
        assert equal (render_mermaid $source) { result: "rendered" }
    }
}

# An `Enterprise_Boundary` draws the same walls and title as a `System_Boundary`, nests
# a `System_Boundary` inside it, and holds a relation between the members of the two.
def test_c4_enterprise_boundary_nests_system_boundary [] {
    let source = "C4Context\n Enterprise_Boundary(ent, \"Big Corp\") {\n  System(core, \"Core\", \"The core\")\n  System_Boundary(sub, \"Sub\") {\n   System(inner, \"Inner\", \"Inside\")\n  }\n }\n Rel(core, inner, \"Calls\")"
    let expected = "┌─ Big Corp ─────┐\n│ ┌──────────┐   │\n│ │ core     │   │\n│ │   Core   │   │\n│ │ The core │   │\n│ └────┬─────┘   │\n│      └┐        │\n│       ▼ Calls  │\n│ ┌─ Sub ──────┐ │\n│ │ ┌────────┐ │ │\n│ │ │ inner  │ │ │\n│ │ │ Inner  │ │ │\n│ │ │ Inside │ │ │\n│ │ └────────┘ │ │\n│ └────────────┘ │\n└────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `Container_Boundary` draws the same walls around the boxes it holds.
def test_c4_container_boundary_walls [] {
    let source = "C4Container\n Container_Boundary(b, \"Boundary\") {\n  Container(api, \"API\", \"NestJS\", \"Handles\")\n }"
    let expected = "┌─ Boundary ──┐\n│ ┌─────────┐ │\n│ │ api     │ │\n│ │   API   │ │\n│ │ NestJS  │ │\n│ │ Handles │ │\n│ └─────────┘ │\n└─────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `BiRel` draws one edge with the arrow at both ends.
def test_c4_birel_arrows_both_ends [] {
    let source = "C4Context\n System(a, \"A\", \"x\")\n System(b, \"B\", \"y\")\n BiRel(a, b, \"together\")"
    let expected = "┌───┐\n│ a │\n│ A │\n│ x │\n└─┬─┘\n  ▲\n  ▼ together\n┌───┐\n│ b │\n│ B │\n│ y │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The directed relations keep the arrow at the target and carry the side they name on
# the edge record; the card draws the pair with its label.
def test_c4_directed_relations_carry_their_side [] {
    let sides = [["Rel_R" "R" ""] ["Rel_L" "L" ""] ["Rel_B" "" "B"] ["Rel_D" "" "B"]]
    for side in $sides {
        let word = ($side | get 0)
        let source = "C4Context\n System(a, \"A\", \"x\")\n System(b, \"B\", \"y\")\n " + $word + "(a, b, \"go\")"
        let card = "┌───┐\n│ a │\n│ A │\n│ x │\n└─┬─┘\n  │\n  ▼ go\n┌───┐\n│ b │\n│ B │\n│ y │\n└───┘"
        assert equal (render $source 80) $card
        let graph = ((parse_c4 $source) | to json --raw | from json)
        let edge = ($graph | get edges | first)
        assert equal ($edge | get from_end) "none"
        assert equal ($edge | get to_end) "arrow"
        assert equal ($edge | get from_side) ($side | get 1)
        assert equal ($edge | get to_side) ($side | get 2)
    }
}

# A close token with no boundary open rejects, and a boundary left open rejects naming
# the header that opened it.
def test_c4_unbalanced_brace_rejects [] {
    let stray = "C4Context\n System(a, \"A\", \"x\")\n }"
    assert error { render_mermaid $stray }
    assert equal (rejection_of $stray) "cannot render: C4Context\n  line 3: }\n  why: no boundary to close"
    let open = "C4Context\n System_Boundary(b, \"B\") {\n  System(a, \"A\", \"x\")"
    assert equal (rejection_of $open) "cannot render: C4Context\n  line 2: System_Boundary(b, \"B\") {\n  why: boundary never closed"
}

# A `Rel` naming an id no statement declared rejects naming that id.
def test_c4_undeclared_id_rejects [] {
    let source = "C4Context\n System(a, \"A\", \"x\")\n Rel(a, ghost, \"r\")"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: C4Context\n  line 3: Rel(a, ghost, \"r\")\n  why: the id ghost is not declared"
}
