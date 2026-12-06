# The pie family's cases and the dispatcher's fallback audit: this file is
# sourced into `test/render.nu` after the plugin itself, so every case here sees
# the same renderer and the same helpers. Run the suite from its entry file:
# `nu plugins/mermaid/test/render.nu`.

# A pie block draws its title, then one bar row per entry in source order: a
# bracketed track, the label, the value as written, and its percent of the sum.
# The track takes what the label and the numbers leave, so every row fills the
# card it was given.
def test_pie_title_and_bars [] {
    let source = "pie title Pets\n\"Dogs\": 6\n\"Cats\": 4"
    let expected = "Title: Pets\n[▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮          ] Dogs 6 (60%)\n[▮▮▮▮▮▮▮▮▮▮               ] Cats 4 (40%)"
    let card = (render $source 40)
    assert equal $card $expected
    assert_card_fits $card 40
}

# A label needs no quotes: a bare one renders as it was written, and a header with
# no `title` draws no title line.
def test_pie_bare_label [] {
    let source = "pie\nDogs: 3\nCats: 1"
    let expected = "[▮▮▮▮▮▮▮▮▮▮▮    ] Dogs 3 (75%)\n[▮▮▮            ] Cats 1 (25%)"
    let card = (render $source 30)
    assert equal $card $expected
    assert_card_fits $card 30
}

# A value of zero keeps its row and its name on an empty track, so a share the
# chart cannot fill is still listed.
def test_pie_value_zero_track [] {
    let source = "pie\n\"Dogs\": 0\n\"Cats\": 4"
    let expected = "[          ] Dogs 0 (0%)\n[▮▮▮▮▮▮▮▮] Cats 4 (100%)"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# The percent floors: three equal thirds read 33 each, never a rounded 34.
def test_pie_percent_floors [] {
    let source = "pie title Pets\n\"Dogs\": 1\n\"Cats\": 1\n\"Fish\": 1"
    let expected = "Title: Pets\n[▮▮▮▮▮          ] Dogs 1 (33%)\n[▮▮▮▮▮          ] Cats 1 (33%)\n[▮▮▮▮▮          ] Fish 1 (33%)"
    let card = (render $source 30)
    assert equal $card $expected
    assert_card_fits $card 30
}

# A pie block is one picture: a value below zero rejects the whole family, so the
# source prints as it arrived instead of a chart scaled from a share nobody meant.
def test_pie_negative_value_falls_back [] {
    let source = "pie title Pets\n\"Dogs\": -6"
    let expected = "mermaid: unrendered — source follows\npie title Pets\n\"Dogs\": -6"
    assert equal (render $source 30) $expected
}

# A value that is not a number is the same: no picture from a number the block did
# not write.
def test_pie_unparsable_value_falls_back [] {
    let source = "pie title Pets\n\"Dogs\": many"
    let expected = "mermaid: unrendered — source follows\npie title Pets\n\"Dogs\": many"
    assert equal (render $source 30) $expected
}

# `%%` comments and blank lines are skipped, not rejected, wherever they sit in
# the block — a comment above the header included.
def test_pie_comments_and_blanks_skipped [] {
    let source = "%% total pets\npie title Pets\n\n\"Dogs\": 6\n%% cats next\nCats: 2"
    let expected = "Title: Pets\n[▮▮▮▮▮▮▮▮▮▮▮    ] Dogs 6 (75%)\n[▮▮▮            ] Cats 2 (25%)"
    let card = (render $source 30)
    assert equal $card $expected
    assert_card_fits $card 30
}

# `pie showData` asks for a table this renderer does not draw, so the whole block
# prints as it arrived rather than as a chart missing what it was asked to show.
def test_pie_unsupported_construct_falls_back [] {
    let source = "pie showData\n\"Dogs\": 6"
    let expected = "mermaid: unrendered — source follows\npie showData\n\"Dogs\": 6"
    assert equal (render $source 30) $expected
}

# Only a card too narrow for the whole label cuts it, and the cut says so with
# `…`; the track keeps its minimum, so the row still names what it drew and still
# fits the card.
def test_pie_label_truncation [] {
    let source = "pie title Pets\n\"DeploymentPipeline\": 6\n\"Cats\": 4"
    let expected = "Title: Pets\n[▮▮▮▮    ] Depl… 6 (60%)\n[▮▮▮      ] Cats 4 (40%)"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# The numbers are the last column to give: a card that cannot hold the written
# value keeps the entry's name and the percent, and cuts the value with `…`.
def test_pie_value_truncation [] {
    let source = "pie\nDogs: 123456"
    let expected = "[▮▮▮▮▮▮▮▮] Dogs … (100%)"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# The title line is cut the same way, the seven cells of `Title: ` spent first.
def test_pie_title_truncation [] {
    let source = "pie title A very long chart title indeed\n\"Dogs\": 6"
    let expected = "Title: A very long chart …\n[▮▮▮▮▮▮▮▮▮▮] Dogs 6 (100%)"
    let card = (render $source 26)
    assert equal $card $expected
    assert_card_fits $card 26
}

# A value may be written as a decimal; the row shows it as written and scales its
# track and its percent from the number it holds.
def test_pie_decimal_values [] {
    let source = "pie\nDogs: 2.5\nCats: 7.5"
    let expected = "[▮▮▮          ] Dogs 2.5 (25%)\n[▮▮▮▮▮▮▮▮▮    ] Cats 7.5 (75%)"
    let card = (render $source 30)
    assert equal $card $expected
    assert_card_fits $card 30
}

# A row holds one width contract at every width: drawn comfortably, every line
# fills exactly the width it was given, the track taking what the name and the
# numbers leave.
def test_pie_comfortable_width [] {
    let source = "pie title Test Split\nUnit: 70\nIntegration: 25\nOther: 5"
    let expected = "Title: Test Split\n[▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮▮                    ] Unit 70 (70%)\n[▮▮▮▮▮▮▮▮▮▮▮▮▮▮                                           ] Integration 25 (25%)\n[▮▮▮                                                              ] Other 5 (5%)"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The first width the comfortable layout ran out at: the row degrades instead of
# drawing past it. The percent is derived, so it goes before the name and the value
# do; a name the width cannot hold whole gives the numbers their floor.
def test_pie_narrow_width [] {
    let source = "pie title Test Split\nUnit: 70\nIntegration: 25\nOther: 5"
    let expected = "Title: Test Split\n[▮▮▮▮▮▮   ] Unit 70\n[▮▮      ] … …(25%)\n[         ] Other 5"
    let card = (render $source 19)
    assert equal $card $expected
    assert_card_fits $card 19
}

# A card too narrow for a track, a name and a number keeps the picture: the track
# shrinks to what the width affords and the parts hold one `…` cell each. The title
# spends its prefix first, and at width 1 one `…` is the whole answer.
def test_pie_extreme_width [] {
    let source = "pie title Test Split\nUnit: 70\nIntegration: 25\nOther: 5"
    let expected = "Title: …\n[▮ ] … …\n[  ] … …\n[  ] … …"
    let card = (render $source 8)
    assert equal $card $expected
    assert_card_fits $card 8
    assert equal (render $source 1) "…\n…\n…\n…"
}

# The contract holds at every width: no line a pie block answers is wider than the
# width it was given, and a bar row still spans exactly that width.
def test_pie_every_width_fits [] {
    let source = "pie title Test Split\nUnit: 70\nIntegration: 25\nOther: 5"
    for width in 1..160 {
        let card = (render $source $width)
        assert_card_fits $card $width
        if $width >= 14 {
            for line in ($card | lines | skip 1) {
                assert equal ($line | str length -g) $width
            }
        }
    }
}

# A pie block with no rows is no chart: the source prints as it arrived.
def test_pie_without_rows_falls_back [] {
    let source = "pie title Pets"
    let expected = "mermaid: unrendered — source follows\npie title Pets"
    assert equal (render $source 30) $expected
}

# The dispatcher draws the families it knows and nothing else. Every other header
# lands on the verbatim fallback, which names the source it did not draw.
def test_unlisted_header_falls_back [] {
    let sources = [
        "erDiagram\n  A ||--o{ B : has"
        "classDiagram\n  Animal <|-- Duck"
        "gantt\n  title A plan"
        "mindmap\n  root"
        "timeline\n  title History"
    ]
    for source in $sources {
        assert equal (render $source 80) ("mermaid: unrendered — source follows\n" + $source)
    }
}
