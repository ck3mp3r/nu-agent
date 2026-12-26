# The treeView family's cases: box-drawing rows, one per node, the root bare and every
# other row prefixed by its ancestor rails and its `├─ ` or `└─ ` connector, with both
# input modes (indentation and box-drawing connectors) building the one card. Run the
# suite from its entry file: `nu plugins/nu/mermaid/test/render.nu`.

# An indented tree names its levels by indentation: children 1 and 2 carry `├─`, the last
# child carries `└─`, and the child nested under the last child takes the blank ancestor
# cell in place of a rail.
def test_treeview_indented_rows_and_ancestor_rails [] {
    let source = "treeView\n root\n  one\n  two\n   deeper"
    let expected = "root\n├─ one\n└─ two\n  └─ deeper"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A child nested under a child that has a later sibling stands on its ancestor's rail,
# and the ancestor's own connector carries the joint.
def test_treeview_three_levels_keep_the_ancestor_rail [] {
    let source = "treeView\n root\n  one\n   deep\n  two"
    let expected = "root\n├─ one\n│ └─ deep\n└─ two"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The box-drawing input reads depth from the connector column and redraws the rows with
# the family's own `├─` and `└─` connectors, never the input's runes.
def test_treeview_box_drawing_input_reads_depth_from_the_column [] {
    let source = "treeView\nroot\n├── src\n│   ├── index.ts\n│   └── lib\n│       └── util.ts\n└── package.json"
    let expected = "root\n├─ src\n│ ├─ index.ts\n│ └─ lib\n│   └─ util.ts\n└─ package.json"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A connector's column is read before the leading blanks drop: an ancestor whose cell is
# all spaces still nests the row under it, so the deeper node stays a child.
def test_treeview_box_drawing_depth_reads_space_prefixed_columns [] {
    let source = "treeView\nroot\n├── a\n    └── deep\n└── other"
    let expected = "root\n├─ a\n│ └─ deep\n└─ other"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let closed = "treeView\nroot\n└── a\n    ├── b\n    └── c"
    let nested = "root\n└─ a\n  ├─ b\n  └─ c"
    let deep = (render $closed 80)
    assert equal $deep $nested
    assert_card_fits $deep 80
}

# The heavy box-drawing variants read the same as the light ones, and the block's
# common indentation drops first.
def test_treeview_heavy_box_drawing_input_and_indented_block [] {
    let source = "treeView-beta\n    root\n    ┣━━ src\n    ┃   ┗━━ index.ts\n    ┗━━ readme.md"
    let expected = "root\n├─ src\n│ └─ index.ts\n└─ readme.md"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A trailing `/` on a label draws as written, and a quoted label loses its quotes.
def test_treeview_directory_slash_and_quoted_label [] {
    let source = "treeView\n root/\n  \"my file.txt\"\n  lib/"
    let expected = "root/\n├─ my file.txt\n└─ lib/"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `## description` draws its own row under its label, the connector cells blank.
def test_treeview_description_draws_on_its_own_row [] {
    let source = "treeView\n root\n  app.ts ## the entry point\n  lib/ ## shared code"
    let expected = "root\n├─ app.ts\n   the entry point\n└─ lib/\n   shared code"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# `:::class` and `icon(name)` accept and draw nothing: the card equals the one the same
# labels without the suffixes draw.
def test_treeview_class_and_icon_suffixes_draw_nothing [] {
    let bare = "treeView\n root\n  app.ts\n  lib/\n   util.ts"
    let marked = "treeView\n root\n  app.ts :::highlight\n  lib/\n   util.ts icon(logos:react) :::cold"
    assert equal (render $marked 80) (render $bare 80)
}

# A root carrying one child draws the `└─` connector alone.
def test_treeview_root_with_one_child [] {
    let source = "treeView\nroot\n  child"
    let expected = "root\n└─ child"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A label longer than the width cuts with the ellipsis.
def test_treeview_long_label_cut_at_width [] {
    let source = "treeView\nroot\n  a very long label indeed that will not fit the card"
    let expected = "root\n└─ a very long label inde…"
    let card = (render $source 30)
    assert equal $card $expected
    assert_card_fits $card 30
}

# Both header spellings read the same block and answer the render record.
def test_render_mermaid_accepts_the_treeview_headers [] {
    for token in [treeView treeView-beta] {
        let source = $token + "\n root\n  one\n   deep"
        assert equal (render_mermaid $source) { result: "rendered" }
    }
}

# A node indented past one level rejects naming the line and the node.
def test_treeview_indent_jump_rejects [] {
    let source = "treeView\n root\n  a\n      b"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: treeView\n  line 4: b\n  why: the node b jumps more than one level"
}

# A label that opens a foreign shape's brackets rejects under the family.
def test_treeview_foreign_shape_rejects [] {
    let source = "treeView\n ((circle))"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: treeView\n  line 2: ((circle))\n  why: not a recognizable treeView statement"
}

# A header with no node line declares no row and rejects under the family.
def test_treeview_empty_body_rejects [] {
    let source = "treeView"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: treeView\n  line 1: treeView\n  why: no nodes declared"
}
