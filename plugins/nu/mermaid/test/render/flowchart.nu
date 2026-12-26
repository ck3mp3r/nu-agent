# The flowchart family's rail, gutter-label, split-chain, comment and narrow-width
# cases: an edge that skips a rank leaves its source, travels beside the boxes and
# re-enters its target, and this file pins where that rail is allowed to write. A
# label crossing a gutter takes a row of its own, and this file pins where it lands.
# It is sourced into `test/render.nu` after the plugin itself, so every case here
# sees the same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A rank-skip edge crosses the whole picture, and every box in it still draws
# whole. The rail steps down into a row of its own under the boxes instead of
# running through the ones beside its source, so Done reads as a box rather than
# as the cell a line closed over. The head-side run starts at the head, so no
# blank stands between the arrowhead and the rail that feeds it.
def test_flowchart_tb_rail_keeps_boxes_whole [] {
    let source = "flowchart TB\n  A[User prompt] --> B{Parse}\n  B -->|tool call| C[Execute tool]\n  B -->|text| D[Reply]\n  C --> E[Feed result back]\n  E --> B\n  D --> F[Done]"
    let expected = "┌─────────────┐\n│ User prompt │\n└──────┬──────┘\n    ┌──┘\n    ▼\n┌───────┐\n│ Parse │◀─────────────────────┐\n└───┬───┘                      │\n    └──┬──────────────┐        │\n       ▼ tool call    ▼ text   │\n┌──────────────┐  ┌───────┐    │\n│ Execute tool │  │ Reply │    │\n└──────┬───────┘  └───┬───┘    │\n       └─┐            └──┐     │\n         ▼               ▼     │\n┌──────────────────┐  ┌──────┐ │\n│ Feed result back │─┐│ Done │ │\n└──────────────────┘ │└──────┘ │\n                     └─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A rail's target may have a box standing right of it, and that box keeps every
# border and its label. The run from the channel stops at the box it meets, so the
# head is joined only by the cells the boxes leave clear between them: a rail never
# cuts through the box beside its target to reach the head.
def test_flowchart_tb_rail_head_starts_past_the_sibling [] {
    let source = "flowchart TB\n  A --> T\n  A --> M\n  T --> X[xxxxxxxxxx]\n  X --> T"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  ├──────┐\n  ▼      ▼\n┌───┐  ┌───┐\n│ T │◀ │ M │───┐\n└─┬─┘  └───┘   │\n  └───┐        │\n      ▼        │\n┌────────────┐ │\n│ xxxxxxxxxx │─┘\n└────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A source whose own row holds another box, with no clear cell to turn down in,
# has no way out to its channel that misses every box. The card leaves that rail
# out rather than cutting a box to route it, so every box drawn is drawn whole.
def test_flowchart_tb_rail_without_a_way_out_is_left_out [] {
    let source = "flowchart TB\n  A --> P[pppppppp]\n  A --> Q[b]\n  P --> R[iiiiiiiiiiiiii]\n  Q --> R\n  P --> A"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  └──┬──────────┐\n     ▼          ▼\n┌──────────┐  ┌───┐\n│ pppppppp │  │ b │\n└────┬─────┘  └─┬─┘\n     └──┬───────┘\n        ▼\n┌────────────────┐\n│ iiiiiiiiiiiiii │\n└────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A rail's own row can carry an earlier rail's channel vertical, and the run that
# leaves its source crosses it. The two cells are one junction: the vertical keeps
# its arms and gains the run's, so the channel reads down its whole length and the
# run reads across it, instead of the later dash erasing the earlier line.
def test_flowchart_tb_rail_runs_cross_merged [] {
    let source = "flowchart TB\n  A --> B\n  B --> C\n  C --> D\n  A --> D\n  B --> D"
    let expected = "┌───┐\n│ A │─┐\n└─┬─┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ B │─┼─┐\n└─┬─┘ │ │\n  │   │ │\n  ▼   │ │\n┌───┐ │ │\n│ C │ │ │\n└─┬─┘ │ │\n  │   │ │\n  ▼   │ │\n┌───┐ │ │\n│ D │◀┴─┘\n└───┘"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# Two rails whose sources stand in different layers with equal right edges would
# pick the same turn column, and the later descent would replace the earlier rail's
# floor glyph so the two channels read as one. Each rail takes a column of its own,
# so both descents keep their floor glyph and their channel.
def test_flowchart_tb_rail_reserves_its_turn_column [] {
    let source = "flowchart TB\n  A --> S1[one]\n  A --> Q1[two]\n  S1 --> S2[thr]\n  Q1 --> Q2[four]\n  S1 --> A\n  S2 --> A"
    let expected = "┌───┐\n│ A │◀────────────┬─┐\n└─┬─┘             │ │\n  └┬────────┐     │ │\n   ▼        ▼     │ │\n┌─────┐  ┌─────┐  │ │\n│ one │─┐│ two │  │ │\n└──┬──┘ │└──┬──┘  │ │\n   │    │   │     │ │\n   ▼    │   ▼     │ │\n┌─────┐ │┌──────┐ │ │\n│ thr │┐││ four │ │ │\n└─────┘││└──────┘ │ │\n       │└─────────┘ │\n       └────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Two rails into one target join the same row of that target. The outer rail's run
# crosses the channel the inner rail already claimed and keeps its arms, so each
# rail reaches the head through a join glyph of its own: the crossing keeps both
# paths, and neither line reads as one that ends under the other.
def test_flowchart_tb_rail_keeps_every_channel_elbow [] {
    let source = "graph TB\n  A --> B\n  B --> C\n  C --> D\n  A --> D\n  B --> D"
    let expected = "┌───┐\n│ A │─┐\n└─┬─┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ B │─┼─┐\n└─┬─┘ │ │\n  │   │ │\n  ▼   │ │\n┌───┐ │ │\n│ C │ │ │\n└─┬─┘ │ │\n  │   │ │\n  ▼   │ │\n┌───┐ │ │\n│ D │◀┴─┘\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A target that sits left of the rail channel is joined to it: the run on the
# target's row starts at the head's own cell, never a cell past it, so the line
# the arrowhead points along is unbroken from the channel to the box.
def test_flowchart_tb_rail_meets_the_head [] {
    let source = "graph TB\n  A --> B\n  A --> C\n  B --> D\n  C --> A"
    let expected = "┌───┐\n│ A │◀───────┐\n└─┬─┘        │\n  ├──────┐   │\n  ▼      ▼   │\n┌───┐  ┌───┐ │\n│ B │  │ C │─┘\n└─┬─┘  └───┘\n  │\n  ▼\n┌───┐\n│ D │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The rail leaves the source box's wall whole: the label row keeps the `│` its
# box was drawn with, and the corner that turns the line down stands in the cell
# beyond the border. No box is ever anchored on its own edge.
def test_flowchart_tb_rail_turns_outside_the_box [] {
    let source = "graph TB\n  A --> B\n  B --> C\n  C --> A"
    let expected = "┌───┐\n│ A │◀┐\n└─┬─┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ B │ │\n└─┬─┘ │\n  │   │\n  ▼   │\n┌───┐ │\n│ C │─┘\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same rail read the other way round: a source with another box under it in
# its own column cannot descend where it stands, so it steps aside into a column
# of its own past the boxes and reaches the rail row from there. The box below
# keeps every border and its label, and the `┬` anchor on the source's bottom
# border and the reserved rail row stay where the suite pins them.
def test_flowchart_lr_rail_clears_the_box_below [] {
    let source = "graph LR\n  A --> B\n  A --> C\n  B --> A"
    let expected = "       ┌───┐\n     ┌▶│ B │\n┌───┐│ └─┬─┘\n│ A │┤   └──┐\n└───┘│ ┌───┐│\n  ▲  └▶│ C ││\n  │    └───┘│\n  │         │\n  └─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A rail's target may have another box stacked under it, and that box keeps every
# border and its label. The chain up to the head walks only the cells the boxes
# leave clear, so it stops at the box it meets and starts again past it: the box
# under the target reads as a box, and no rail glyph lands in its rows. The climbs
# that cross the across run of another rail join it, so neither line reads as one
# laid over the other.
def test_flowchart_lr_rail_chain_starts_past_the_sibling [] {
    let source = "graph LR\n  A --> B\n  A --> C\n  B --> X\n  B --> W\n  C --> X\n  X --> A\n  X --> C"
    let expected = "              ┌───┐\n            ┌▶│ X │ ┐\n┌───┐  ┌───┐│ └─┬─┘ │ ┌───┐\n│ A │─▶│ B │┤   └──┐└▶│ C │\n└─┬─┘  └───┘│ ┌───┐│  └─┬─┘\n  ▲         └▶│ W ││    │\n  │           └───┘│    │\n  │             │  │    │\n  ├─────────────┼──┼────┤\n  │             └──┼────┘\n  └────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Two rails leave one source across the same turn row, and each keeps the elbow
# that turns it down into a descent of its own. The later rail's run joins the
# corner the earlier rail drew instead of replacing it with a dash, so both
# descents hang from a glyph rather than one hanging under a broken line.
def test_flowchart_lr_rail_keeps_every_turn_elbow [] {
    let source = "graph LR\n  A --> B\n  A --> C\n  B --> X\n  C --> X\n  C --> W\n  C --> G\n  X --> A\n  X --> B"
    let expected = "              ┌───┐\n            ┌▶│ X │\n       ┌───┐│ └─┬─┘\n     ┌▶│ B │┤   └──┬┐\n┌───┐│ └───┘│ ┌───┐││\n│ A │┤   ▲  ├▶│ W │││\n└───┘│ ┌───┐│ └───┘││\n  ▲  └▶│ C │┤      ││\n  │    └───┘│ ┌───┐││\n  │      │  └▶│ G │││\n  │      │    └───┘││\n  │      │         ││\n  └──────┼─────────┘│\n         └──────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The same walk on a shape whose head another rail leaves alone: the sibling under
# the target keeps its borders and its label, and the `▲` head stands in the free
# row under the target, so the card shows the join the boxes allow.
def test_flowchart_lr_rail_chain_leaves_the_head_at_the_target [] {
    let source = "graph LR\n  A --> B\n  A --> C\n  B --> D\n  C --> D\n  C --> E\n  D --> A\n  D --> B"
    let expected = "       ┌───┐  ┌───┐\n     ┌▶│ B │┬▶│ D │\n┌───┐│ └───┘│ └─┬─┘\n│ A │┤   ▲  │   └──┬┐\n└───┘│ ┌───┐│ ┌───┐││\n  ▲  └▶│ C │┴▶│ E │││\n  │    └───┘  └───┘││\n  │      │         ││\n  └──────┼─────────┘│\n         └──────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A climbing rail's `│` can meet an earlier rail's across-run dash: the climb takes
# a cell the run already owns. The two paths share one junction instead of the
# climb replacing the dash, so both rails read from the head to the target — the
# chain up keeps its column and the across run stays one line.
def test_flowchart_lr_rail_climbs_cross_merged [] {
    let source = "graph LR\n  A --> B\n  A --> C\n  B --> X\n  B --> W\n  C --> X\n  X --> A\n  X --> C"
    let expected = "              ┌───┐\n            ┌▶│ X │ ┐\n┌───┐  ┌───┐│ └─┬─┘ │ ┌───┐\n│ A │─▶│ B │┤   └──┐└▶│ C │\n└─┬─┘  └───┘│ ┌───┐│  └─┬─┘\n  ▲         └▶│ W ││    │\n  │           └───┘│    │\n  │             │  │    │\n  ├─────────────┼──┼────┤\n  │             └──┼────┘\n  └────────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Two labelled edges leave one source across the same gutter, and each label keeps
# its text whole on a row of its own, above the arrow it names: neither label
# erases the other, and no label lands on a box glyph. The row the line leaves the
# source on carries the arm that turns it and no dash run, so the line reads as a
# turn into the gutter rather than as a run that ends nowhere.
def test_flowchart_lr_gutter_labels_share_their_source [] {
    let source = "graph LR\n  A -->|no| B\n  A -->|call| C"
    let expected = "      no   ┌───┐\n     ┌────▶│ B │\n┌───┐│     └───┘\n│ A │┤\n└───┘│call ┌───┐\n     └────▶│ C │\n           └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Three labels crossing one gutter: one row each, in the order their arrows land,
# so the rule that gives a label a row of its own holds past the two-label shape.
def test_flowchart_lr_gutter_labels_three_from_one_source [] {
    let source = "graph LR\n  A -->|one| B\n  A -->|two| C\n  A -->|three| D"
    let expected = "      one   ┌───┐\n     ┌─────▶│ B │\n     │      └───┘\n     │\n┌───┐│two   ┌───┐\n│ A │┼─────▶│ C │\n└───┘│      └───┘\n     │\n     │three ┌───┐\n     └─────▶│ D │\n            └───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A fan of labelled edges can outnumber the rows the boxes leave free: here the
# two columns leave five rows for six labels. The rows past the picture take the
# rest, so the card grows by a row rather than letting a label sit on an occupied
# one — "6" takes the new row and "3" keeps the row it has.
def test_flowchart_lr_gutter_labels_grow_past_the_boxes [] {
    let source = "graph LR\n  A -->|1| X\n  A -->|2| X\n  A -->|3| Y\n  A -->|4| Y\n  A -->|5| X\n  A -->|6| Y"
    let expected = "      1 ┌───┐\n     ┌─▶│ X │\n┌───┐│2 └───┘\n│ A │┤4\n└───┘│3 ┌───┐\n     └─▶│ Y │\n      5 └───┘\n      6"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Every crossing edge lands a head on its target's row, so those rows are held
# before the first label is placed. A label that would otherwise take a row below
# its arrow walks past the held rows instead of overwriting the dash run the arrow
# reads by, and the last of the six grows the card like the case above.
def test_flowchart_lr_gutter_labels_keep_every_dash_run [] {
    let source = "graph LR\n  A -->|1| X\n  A -->|2| X\n  A -->|3| X\n  A -->|4| X\n  A -->|5| X\n  A -->|6| Y"
    let expected = "      1 ┌───┐\n     ┌─▶│ X │\n┌───┐│2 └───┘\n│ A │┤3\n└───┘│4 ┌───┐\n     └─▶│ Y │\n      5 └───┘\n      6"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A layer of boxes too wide for the card is cut, not drawn past the width: the
# labels shrink to the budget their widest layer can keep, one character of each
# surviving before the `…`. A mirror keeps every width, so the fit one direction
# measured answers the other, and a bottom-to-top fan is cut the same way.
def test_flowchart_tb_fan_label_truncation [] {
    let source = "graph TB\n  R --> A[aaaaaaaaaaaaaaaaaaaa]\n  R --> B[bbbbbbbbbbbbbbbbbbbb]\n  R --> C[cccccccccccccccccccc]\n  R --> D[dddddddddddddddddddd]\n  R --> E[eeeeeeeeeeeeeeeeeeee]"
    let expected = "┌───┐\n│ R │\n└─┬─┘\n  └───┬───────────────┬───────────────┬───────────────┬───────────────┐\n      ▼               ▼               ▼               ▼               ▼\n┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐  ┌────────────┐\n│ aaaaaaaaa… │  │ bbbbbbbbb… │  │ ccccccccc… │  │ ddddddddd… │  │ eeeeeeeee… │\n└────────────┘  └────────────┘  └────────────┘  └────────────┘  └────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
    let mirrored = (render ($source | str replace "graph TB" "graph BT") 80)
    assert_card_fits $mirrored 80
}

# The bottom rung of the label ladder: the budget never falls below two cells
# while the fan still fits at that width, so the five-box fan keeps two label
# cells (one character and its `…`) and needs 38 — five six-cell boxes and the
# four two-cell gutters between them. The case pins that rung at its own floor;
# one cell narrower the ladder spends the last label character and closes the
# gutters instead, and the card below that is clipped.
def test_flowchart_tb_fan_label_floor [] {
    let source = "graph TB\n  R --> A[aaaaaaaaaaaaaaaaaaaa]\n  R --> B[bbbbbbbbbbbbbbbbbbbb]\n  R --> C[cccccccccccccccccccc]\n  R --> D[dddddddddddddddddddd]\n  R --> E[eeeeeeeeeeeeeeeeeeee]"
    let expected = "┌───┐\n│ R │\n└─┬─┘\n  ├───────┬───────┬───────┬───────┐\n  ▼       ▼       ▼       ▼       ▼\n┌────┐  ┌────┐  ┌────┐  ┌────┐  ┌────┐\n│ a… │  │ b… │  │ c… │  │ d… │  │ e… │\n└────┘  └────┘  └────┘  └────┘  └────┘"
    let card = (render $source 38)
    assert equal $card $expected
    assert_card_fits $card 38
}

# A three-box fan drawn at twelve cells. The ladder spends the label characters
# and then the gutters, and the tightest drawing it reaches — three five-cell
# boxes with nothing between them — still stands fifteen cells, so the clip holds
# every line to twelve and the last box loses its right border.
def test_fan_narrow_three_leaves_fits [] {
    let source = "flowchart TB\n  R --> A[aaaa]\n  R --> B[bb]\n  R --> C[c]"
    let expected = "┌───┐\n│ R │\n└─┬─┘\n  ├────┬────\n  ▼    ▼\n┌───┐┌───┐┌─\n│ … ││ … ││\n└───┘└───┘└─"
    let card = (render $source 12)
    assert equal $card $expected
    assert_card_fits $card 12
}

# Five bands at eight cells: the tightest drawing stands twenty-five cells, so
# the clip cuts every line to eight and the boxes past it fall away rather than
# spilling past the card.
def test_fan_narrow_clips [] {
    let source = "flowchart TB\n  R --> A[aaaa]\n  R --> B[bbbb]\n  R --> C[cccc]\n  R --> D[dddd]\n  R --> E[eeee]"
    let expected = "┌───┐\n│ R │\n└─┬─┘\n  ├────┬\n  ▼    ▼\n┌───┐┌──\n│ … ││ …\n└───┘└──"
    let card = (render $source 8)
    assert equal $card $expected
    assert_card_fits $card 8
}

# Two bands at ten cells: the two-cell budget and the two-cell gutters stand
# twelve cells wide, so the ladder spends the label character first and then the
# gutters, and the tightest drawing stands ten cells — five a box, none between
# them — and the card holds it whole. One cell narrower the clip takes the last
# border rather than the card.
def test_fan_degrade_rungs_order [] {
    let source = "flowchart TB\n  R --> A[aaa]\n  R --> B[bbb]"
    let expected = "┌───┐\n│ R │\n└─┬─┘\n  ├────┐\n  ▼    ▼\n┌───┐┌───┐\n│ … ││ … │\n└───┘└───┘"
    let card = (render $source 10)
    assert equal $card $expected
    assert_card_fits $card 10
    let clipped = (render $source 9)
    assert equal (($clipped | lines | last)) "└───┘└───"
    assert_card_fits $clipped 9
}

# The tightest fan three bands can draw stands fifteen cells — five a box, none
# between them — and a fifteen-cell card holds it whole, every border drawn. One
# cell narrower the clip takes the last border of the last box.
def test_fan_floor_boundary [] {
    let source = "flowchart TB\n  R --> A[aaaa]\n  R --> B[bbbb]\n  R --> C[cccc]"
    let expected = "┌───┐\n│ R │\n└─┬─┘\n  ├────┬────┐\n  ▼    ▼    ▼\n┌───┐┌───┐┌───┐\n│ … ││ … ││ … │\n└───┘└───┘└───┘"
    let card = (render $source 15)
    assert equal $card $expected
    assert_card_fits $card 15
    let clipped = (render $source 14)
    assert equal (($clipped | lines | last)) "└───┘└───┘└───"
    assert_card_fits $clipped 14
}

# A one-line chain splits on `;` into the same statements the multi-line block
# carries, so it draws the left-to-right chain card.
def test_flowchart_lr_split_chain [] {
    let expected = "┌───┐  ┌───┐  ┌───┐\n│ A │─▶│ B │─▶│ C │\n└───┘  └───┘  └───┘"
    let card = (render "graph LR; A-->B-->C" 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `%%` line is a comment wherever it sits, above the header included: the
# statement splitter drops it, so the block renders as if the line were absent and
# the header below it still names the family. Pie accepts its comments the same
# way, as `test_pie_comments_and_blanks_skipped` pins.
def test_flowchart_comment_above_header_renders [] {
    let source = "%% note\nflowchart TB\n  A --> B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# An interior `%%` line is a comment too: the splitter drops it, so the edges
# around it draw as if it were absent.
def test_flowchart_comment_interior_renders [] {
    let source = "flowchart TB\n  %% hello\n  A --> B"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  │\n  ▼\n┌───┐\n│ B │\n└───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The comment rule is whole-line: a `%%` inside a node label is label text, not a
# comment, so the box draws it as written.
def test_flowchart_label_comment_text_stays_literal [] {
    let source = "flowchart TB\n  A --> B[%% note]"
    let expected = "┌───┐\n│ A │\n└─┬─┘\n  └──┐\n     ▼\n┌─────────┐\n│ %% note │\n└─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}
