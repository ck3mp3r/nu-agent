# The label cut's budget cases: `label_cut` is shared by every family, so its
# contract is pinned here once rather than per family. The budget is the cells the
# label may occupy, which makes budget one the ellipsis alone. This file is
# sourced into `test/render.nu` after the plugin itself, so every case here sees
# the same helpers. Run the suite from its entry file:
# `nu plugins/nu/mermaid/test/render.nu`.

# A budget of one cell cuts to the ellipsis alone: the label may occupy the one
# cell it was given, and the ellipsis says text was dropped.
def test_label_cut_budget_one_cuts_to_ellipsis [] {
    assert equal (label_cut "abcdef" 1) "…"
}

# A budget of two cells keeps one label character beside the ellipsis.
def test_label_cut_budget_two_unchanged [] {
    assert equal (label_cut "abcdef" 2) "a…"
}

# A budget of three cells keeps two label characters beside the ellipsis.
def test_label_cut_budget_three_unchanged [] {
    assert equal (label_cut "abcdef" 3) "ab…"
}

# The budget-one cut is the ellipsis for any label of more than one cell.
def test_label_cut_budget_one_short_label [] {
    assert equal (label_cut "exactly!" 1) "…"
}
