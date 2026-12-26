# The timeline family's cases: a period grid — one column per period in declaration
# order, its header box over one plain text row per event — with `title` and `section`
# accepted and drawing nothing. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# Two period lines stand side by side, each event under its own header.
def test_timeline_two_periods_columns [] {
    let source = "timeline\n 2021 : Event A\n 2022 : Event B"
    let expected = "┌─────────┐ ┌─────────┐\n│ 2021    │ │ 2022    │\n└─────────┘ └─────────┘\n│ Event A │ │ Event B │\n└─────────┘ └─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A period line with two events carries two event rows under its header, in written
# order; the column beside it stands no rows below its own header.
def test_timeline_period_with_two_events [] {
    let source = "timeline\n 2021 : Event A : Event B\n 2022"
    let expected = "┌─────────┐ ┌──────┐\n│ 2021    │ │ 2022 │\n└─────────┘ └──────┘\n│ Event A │\n│ Event B │\n└─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A period line with no `:` declares the period alone: its header box draws, and no wall
# or event row stands under it.
def test_timeline_period_only_line [] {
    let source = "timeline\n 2021\n 2022 : Event B"
    let expected = "┌──────┐ ┌─────────┐\n│ 2021 │ │ 2022    │\n└──────┘ └─────────┘\n         │ Event B │\n         └─────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# Three period lines stand left to right in declaration order.
def test_timeline_three_columns_keep_declaration_order [] {
    let source = "timeline\n 2020 : A\n 2021 : B\n 2022 : C"
    let expected = "┌──────┐ ┌──────┐ ┌──────┐\n│ 2020 │ │ 2021 │ │ 2022 │\n└──────┘ └──────┘ └──────┘\n│ A    │ │ B    │ │ C    │\n└──────┘ └──────┘ └──────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A long event cuts to the card: its band shrinks and its text carries the ellipsis.
def test_timeline_long_event_cut_at_width [] {
    let source = "timeline\n 2021 : a long event that will not fit\n 2022 : B"
    let expected = "┌─────────────┐ ┌──────┐\n│ 2021        │ │ 2022 │\n└─────────────┘ └──────┘\n│ a long eve… │ │ B    │\n└─────────────┘ └──────┘"
    let card = (render $source 24)
    assert equal $card $expected
    assert_card_fits $card 24
}

# `title` and `section` lines accept and draw nothing: the card equals the body's
# without them, and their physical lines still count for a later reject.
def test_timeline_title_and_section_draw_nothing [] {
    let bare = "timeline\n 2021 : Event A\n 2022 : Event B"
    let wrapped = "timeline\n title History\n section Early\n 2021 : Event A\n 2022 : Event B"
    assert equal (render $wrapped 80) (render $bare 80)
    let late = "timeline\n title History\n : Event"
    assert equal (rejection_of $late) "cannot render: timeline\n  line 3: : Event\n  why: the period is missing before the :"
}

# The header reads as the timeline family and answers the render record.
def test_render_mermaid_accepts_the_timeline_header [] {
    let source = "timeline\n 2021 : Event A\n 2022 : Event B"
    assert equal (render_mermaid $source) { result: "rendered" }
}

# A colour statement stands outside this round and rejects under the family.
def test_timeline_colour_statement_rejects [] {
    let source = "timeline\n 2021 : Event A\n style 2021 fill:#f00"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: timeline\n  line 3: style 2021 fill:#f00\n  why: not a recognizable timeline statement"
}

# An event line that opens with `:` carries no period text and rejects naming the line.
def test_timeline_event_line_starting_with_colon_rejects [] {
    let source = "timeline\n : Event"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: timeline\n  line 2: : Event\n  why: the period is missing before the :"
}

# A body with no period line declares no column and rejects under the family.
def test_timeline_empty_body_rejects [] {
    let source = "timeline\n title Only"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: timeline\n  line 1: timeline\n  why: no nodes declared"
}
