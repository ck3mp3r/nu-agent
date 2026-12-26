# The architecture family's cases: `architecture-beta` and `architecture` read a
# block of `group`, `service` and `junction` declarations with `in` membership and
# side-lettered edges, translated into the flowchart statements the engine draws.
# This file is sourced into `test/render.nu` after the plugin itself, so every case
# here sees the same renderer and the same helpers. Run the suite from its entry
# file: `nu plugins/nu/mermaid/test/render.nu`.

# The mermaid doc's basic example: one group, its four services, and three
# side-lettered edges. The group draws the flowchart's container wall and title,
# the services their labelled boxes, and the edges drop their side letters.
def test_architecture_group_and_services [] {
    let source = "architecture-beta\n group api(cloud)[API]\n service db(database)[Database] in api\n service disk1(disk)[Storage] in api\n service disk2(disk)[Storage] in api\n service server(server)[Server] in api\n db:L -- R:server\n disk1:T -- B:disk2\n db:R --> L:disk2"
    let expected = "┌─ API ─────────────────────┐\n│ ┌──────────┐  ┌─────────┐ │\n│ │ Database │  │ Storage │ │\n│ └────┬─────┘  └────┬────┘ │\n│      ├───────────┬─┘      │\n│      ▼           │        │\n│ ┌─────────┐  ┌────────┐   │\n│ │ Storage │  │ Server │   │\n│ └─────────┘  └────────┘   │\n└───────────────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A junction is a node of its own: it draws the bare box the id names, and the
# edges either side of it meet its box where the flow layout puts them.
def test_architecture_junction_draws_its_box [] {
    let source = "architecture-beta\n group api(cloud)[API]\n service db(database)[Database] in api\n service server(server)[Server] in api\n junction j in api\n db:R -- L:j\n j:R -- L:server"
    let expected = "┌─ API ────────┐\n│ ┌──────────┐ │\n│ │ Database │ │\n│ └────┬─────┘ │\n│   ┌──┘       │\n│   │          │\n│ ┌───┐        │\n│ │ j │        │\n│ └─┬─┘        │\n│   └─┐        │\n│     │        │\n│ ┌────────┐   │\n│ │ Server │   │\n│ └────────┘   │\n└──────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A group whose `in` names another group nests under it, and the two walls carry
# the labels their brackets name; the double-paren and pack icons drop.
def test_architecture_nested_groups_keep_their_titles [] {
    let source = "architecture-beta\n group outer((cloud))[\"Outer\"]\n group inner(pack:name)[Inner] in outer\n service a(server)[A] in inner\n service b(server)[B] in outer\n a:R --> L:b"
    let expected = "┌─ Outer ────────────┐\n│ ┌───┐  ┌─ Inner ─┐ │\n│ │ B │  │ ┌───┐   │ │\n│ └───┘  │ │ A │   │ │\n│        │ └───┘   │ │\n│        └─────────┘ │\n└────────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An edge labelled mid-arrow keeps its text, drawn the way the flowchart draws a
# labelled edge.
def test_architecture_labelled_edge_carries_its_text [] {
    let source = "architecture-beta\n service db(database)[Database]\n service srv(server)[Server]\n db:L -- reads --> R:srv"
    let expected = "┌──────────┐\n│ Database │\n└────┬─────┘\n    ┌┘\n    ▼ reads\n┌────────┐\n│ Server │\n└────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `<--` edge draws the card the flowchart's own `db <-- srv` draws, and the
# `architecture` header token reads the same block.
def test_architecture_reversed_head_edge_draws_the_flowchart_card [] {
    let body = "\n service db(disk)[Data]\n service srv(disk)[Host]\n db:R <-- L:srv"
    let card = (render ("architecture-beta" + $body) 80)
    assert equal $card (render "flowchart TB\n db[Data] <-- srv[Host]" 80)
    assert equal (render ("architecture" + $body) 80) $card
    assert not ($card | str contains "unrendered")
    assert_card_fits $card 80
}

# The tool call accepts the architecture header and draws the block through the
# flowchart engine rather than rejecting it as an unknown family.
def test_render_mermaid_accepts_the_architecture_header [] {
    let source = "architecture-beta\n group api(cloud)[API]\n service db(database)[Database] in api\n db:L -- R:server"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# A member whose `in` names a group the block never declares rejects naming that
# group, the statement as written, and its physical line.
def test_architecture_missing_group_rejects [] {
    let source = "architecture-beta\n service db[Database] in api\n db:L -- R:s"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: architecture-beta\n  line 2: service db[Database] in api\n  why: the group api is not declared"
}

# A group declared twice rejects at the second declaration.
def test_architecture_group_declared_twice_rejects [] {
    let source = "architecture-beta\n group api\n group api\n service db in api"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: architecture-beta\n  line 3: group api\n  why: the group api is declared twice"
}

# A group that is nested inside itself — directly or by a ring of `in` lines — rejects at
# the declaration that closes the ring, rather than drawing a card with its contained
# groups and members silently dropped.
def test_architecture_group_cycle_rejects [] {
    let source = "architecture-beta\n group a in a"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: architecture-beta\n  line 2: group a in a\n  why: the group a is nested inside itself"
    let ring = "architecture-beta\n group a in b\n group b in a"
    assert error { render_mermaid $ring }
    assert equal (rejection_of $ring) "cannot render: architecture-beta\n  line 2: group a in b\n  why: the group a is nested inside itself"
}

# An edge with no side letters between its ids rejects under the declared family:
# architecture edges are the side-lettered form only.
def test_architecture_missing_side_rejects [] {
    let source = "architecture-beta\n service db[Database]\n service s[Server]\n db -- s"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: architecture-beta\n  line 4: db -- s\n  why: not a recognizable architecture-beta statement"
}

# A declaration the grammar cannot close rejects under the declared family, naming
# the statement as written and its line.
def test_architecture_unclosed_declaration_rejects [] {
    let source = "architecture-beta\n service db(database[Database]\n db:L -- R:s"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: architecture-beta\n  line 2: service db(database[Database]\n  why: not a recognizable architecture-beta statement"
}
