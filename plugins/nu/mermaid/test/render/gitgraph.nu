# The gitgraph family's cases: commits on branch rails in commit order — a row per
# branch, a column per commit or merge event, with the elbows a branch and a merge join
# their rails by. This file is sourced into `test/render.nu` after the plugin itself, so
# every case here sees the same renderer and the same helpers. Run the suite from its
# entry file: `nu plugins/nu/mermaid/test/render.nu`.

# Commits before any `branch` stand on `main`, one column each, each id above its dot.
def test_gitgraph_commits_on_main [] {
    let source = "gitGraph\n commit id: \"one\"\n commit id: \"two\""
    let expected = "  one   two\n●─────●"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `branch` opens an elbow from the parent rail down onto the new row, and the commits
# after it draw on that row.
def test_gitgraph_branch_opens_an_elbow [] {
    let source = "gitGraph\n commit id: \"one\"\n branch dev\n commit"
    let expected = "  one\n●─────┐\n      │\n      │\n      │\n      ●"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A `checkout` switches the pen to the branch it names, and a `merge` joins the merged
# rail end to the current rail with an elbow, the dot standing on the current rail.
def test_gitgraph_checkout_and_merge [] {
    let source = "gitGraph\n commit id: \"one\"\n branch dev\n commit id: \"two\"\n checkout main\n commit id: \"three\"\n merge dev id: \"merge\""
    let expected = "  one             three   merge\n●───────┬───────●───────●\n        │               │\n        │               │\n        │ two           │\n        ●───────────────┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The merged branch's rail ends at the merge column, where its elbow joins the current
# rail; a commit after the merge draws on the current row.
def test_gitgraph_merged_rail_ends_at_the_merge [] {
    let source = "gitGraph\n commit id: \"a\"\n branch dev\n commit id: \"b\"\n checkout main\n merge dev\n commit id: \"c\""
    let expected = "  a           c\n●───┬───●───●\n    │   │\n    │   │\n    │ b │\n    ●───┘"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# A commit's tag draws on the row below its dot.
def test_gitgraph_tag_draws_below_the_dot [] {
    let source = "gitGraph\n commit id: \"one\" tag: \"v1.0\""
    let expected = "  one\n●\n  v1.0"
    let card = (render $source 80)
    assert equal $card $expected
    assert_card_fits $card 80
}

# The `type` and `order` attributes are accepted and stay out of the card: the card is
# the one the same commits without them draw.
def test_gitgraph_type_and_order_attributes_ignored [] {
    let plain = "gitGraph\n commit id: \"one\"\n commit id: \"two\""
    let attributed = "gitGraph\n commit id: \"one\" type: HIGHLIGHT order: 2\n commit id: \"two\" type: REVERSE"
    assert equal (render $attributed 80) (render $plain 80)
}

# Both header spellings read the same block and answer the render record.
def test_render_mermaid_accepts_the_gitgraph_headers [] {
    for token in [gitGraph gitgraph] {
        let source = $token + "\n commit id: \"one\"\n branch dev\n commit"
        assert equal (render_mermaid $source) { result: "rendered" }
    }
}

# `cherry-pick` stands outside this round and rejects under the family.
def test_gitgraph_cherry_pick_rejects [] {
    let source = "gitGraph\n commit id: \"one\"\n cherry-pick id: \"one\""
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: gitGraph\n  line 3: cherry-pick id: \"one\"\n  why: not a recognizable gitGraph statement"
}

# A statement outside the accepted set rejects under the family.
def test_gitgraph_unknown_statement_rejects [] {
    let source = "gitGraph\n frobnicate"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: gitGraph\n  line 2: frobnicate\n  why: not a recognizable gitGraph statement"
}

# A `merge` accepts `id:` and nothing else: a `tag:` on a merge rejects under the
# family, as does a `type:` or `order:` there.
def test_gitgraph_merge_rejects_a_commit_only_attribute [] {
    let tagged = "gitGraph\n commit id: \"one\"\n branch dev\n commit\n checkout main\n merge dev tag: \"nope\""
    assert error { render_mermaid $tagged }
    assert equal (rejection_of $tagged) "cannot render: gitGraph\n  line 6: merge dev tag: \"nope\"\n  why: not a recognizable gitGraph statement"
    let typed = "gitGraph\n commit id: \"one\"\n branch dev\n commit\n checkout main\n merge dev type: HIGHLIGHT"
    assert equal (rejection_of $typed) "cannot render: gitGraph\n  line 6: merge dev type: HIGHLIGHT\n  why: not a recognizable gitGraph statement"
}

# A `merge` of a branch the block never declared rejects naming that branch.
def test_gitgraph_merge_of_undeclared_branch_rejects [] {
    let source = "gitGraph\n commit\n merge ghost"
    assert error { render_mermaid $source }
    assert equal (rejection_of $source) "cannot render: gitGraph\n  line 3: merge ghost\n  why: the branch ghost is not declared"
}
