//! The agentflow family's golden cards: the shape aliases, the `flow` containers
//! and the edges the Nushell suite pins in `agentflow.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::super::fixtures::{assert_rejection, mermaid_engine, refusal};
use super::pins::assert_pins;
use super::support::{assert_case, card_of, cases_of, first_case_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case `agentflow.nu` pins, THEN THE card SHALL be
/// the card the Nushell suite expects, cell for cell, at the case's own width:
/// the aliased shapes, the nested flows and the headless dotted and crossed
/// edges.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_agentflow_cases() -> Result<()> {
    // -- Setup & Fixtures
    let cases = cases_of("agentflow.nu")?;
    assert!(
        cases.len() == 4,
        "the Nushell suite pins four plain agentflow cases, read {}",
        cases.len()
    );
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for case in &cases {
        let card = card_of(&mut engines, temp.path(), case).await?;
        assert_case(&card, case);
    }
    Ok(())
}

/// WHEN the Lua twin draws the labelled edge and chain case `agentflow.nu` pins,
/// and the headless dotted edge case beside it, THEN THE cards SHALL be the cards
/// the Nushell suite expects: a label mid-arrow draws the flowchart's own labelled
/// edge, and `-.-` draws the flowchart's headless dotted run.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_agentflow_labelled_and_dotted_cases() -> Result<()> {
    // -- Setup & Fixtures
    let names = [
        "test_agentflow_labelled_edge_and_chain",
        "test_agentflow_headless_dotted_edge",
    ];
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for name in names {
        let case = first_case_of("agentflow.nu", name)?;
        let card = card_of(&mut engines, temp.path(), &case).await?;
        assert_case(&card, &case);
    }
    Ok(())
}

/// WHEN an agentflow case draws the piped dotted edge, the chain beside its
/// labelled edge or the default direction beside the named one, THEN THE Lua twin
/// SHALL draw the card `agentflow.nu` pins for each of them.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_agentflow_pinned_cards() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    let pins = assert_pins(&mut engines, temp.path(), "agentflow.nu").await?;
    assert_eq!(
        pins, 6,
        "the case file pins six cards the plain reader skips"
    );
    Ok(())
}

/// WHEN an agentflow block names an alias outside the table, carries a tail the
/// shape grammar does not name, or leaves a `flow` open, THEN THE call SHALL fail
/// with the three-line message `agentflow.nu` pins.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_agentflow_rejects() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let engine = mermaid_engine(temp.path(), 80)?;

    // -- Exec & Check
    for (source, three_lines) in [
        (
            "agentflow\n a[A]@{ shape: blob }",
            "cannot render: agentflow\n  line 2: a[A]@{ shape: blob }\n  why: unknown agentflow shape",
        ),
        (
            "agentflow\n a[A]@{ shape: task",
            "cannot render: agentflow\n  line 2: a[A]@{ shape: task\n  why: not a recognizable agentflow statement",
        ),
        (
            "agentflow\n a[A]@{ shape: task, label: x }",
            "cannot render: agentflow\n  line 2: a[A]@{ shape: task, label: x }\n  why: not a recognizable agentflow statement",
        ),
        (
            "agentflow\n flow f\n  a --> b",
            "cannot render: agentflow\n  line 2: flow f\n  why: flow never closed",
        ),
    ] {
        let message = refusal(&engine, source).await?;
        assert_rejection(&message, three_lines);
    }
    Ok(())
}

// endregion: --- Tests
