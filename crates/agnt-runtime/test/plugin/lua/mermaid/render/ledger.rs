//! The sweep's population: the Nushell suite is the spec of record, so every block
//! of it that pins a card is read by the plain case reader, read by the pin reader,
//! or ruled here. A block that pins a card and that no reader reads fails this
//! module until it is seeded or ruled.
//!
//! Three of the suite's files pin no card at all, and so are outside the sweep:
//! `labels.nu` pins the shared `label_cut` helper directly, `rows.nu` the box-row
//! builder and `glyphs.nu` the end-glyph table. The twin exposes every global as a
//! declared command, so none of those helpers can be called from the gate; their
//! contract is pinned through the cards that cut a label and draw a glyph — the fan
//! label rungs and the shape cases of `flowchart.nu`, the subgraph title cut of
//! `subgraph.nu`, the state description and note cuts of `state.nu`, the treeview
//! and kanban label cuts, and the ends and shapes files.
//!
//! `contract.nu`'s block that draws at width -1 is ruled here too: see `RULED`.

use super::super::super::support::Result;
use super::pins::{nu_case_files, unseeded_blocks};

// region:    --- Tests

/// WHEN the sweep walks the Nushell suite, THEN THE blocks that pin a card SHALL
/// each be seeded or ruled, and SHALL no ruling name a block the sweep already
/// reads.
#[test]
fn test_plugin_lua_mermaid_render_sweep_accounts_for_every_card_block() -> Result<()> {
    // -- Setup & Fixtures
    let mut found = Vec::new();
    for file in nu_case_files()? {
        for name in unseeded_blocks(&file)? {
            found.push(format!("{file}/{name}"));
        }
    }
    let ruled: Vec<String> = RULED
        .iter()
        .map(|(file, name, _)| format!("{file}/{name}"))
        .collect();

    // -- Exec & Check
    let unaccounted: Vec<&String> = found.iter().filter(|it| !ruled.contains(it)).collect();
    assert!(
        unaccounted.is_empty(),
        "the sweep reads no card for these blocks: {unaccounted:?}"
    );
    let stale: Vec<&String> = ruled.iter().filter(|it| !found.contains(it)).collect();
    assert!(
        stale.is_empty(),
        "the sweep already reads a card for these ruled blocks: {stale:?}"
    );
    for (file, name, why) in RULED {
        assert!(
            !why.is_empty(),
            "the ruling for `{file}/{name}` carries no reason"
        );
    }
    Ok(())
}

// endregion: --- Tests

// region:    --- Fixtures

/// The blocks the sweep leaves unpinned, each with the reason it pins no card the
/// twin can be handed.
const RULED: &[(&str, &str, &str)] = &[(
    "contract.nu",
    "test_render_negative_width_draws_the_default_card",
    "the case draws at width -1 and at width 80 and pins them equal; the width \
     reaches the twin from the host as a published column count, so the twin is \
     never handed a negative width, and its own zero-width rule is pinned at the \
     tool boundary",
)];

// endregion: --- Fixtures
