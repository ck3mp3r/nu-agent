//! The flowchart family's node shapes: the stadium, cylinder, subroutine, hexagon,
//! parallelogram, trapezoid and asymmetric boxes, every case the Nushell suite pins
//! in `flowchart-shapes-round.nu` and `flowchart-shapes-pointed.nu`.

use std::collections::HashMap;

use super::super::super::support::Result;
use super::support::{assert_case, card_of, cases_of};

// region:    --- Tests

/// WHEN the Lua twin draws each case the two shape files pin, THEN THE card SHALL
/// be the card the Nushell suite expects, cell for cell, at the case's own width:
/// the rounded brackets, the leaning and pointed sides, and each shape in the
/// direction the case names.
#[tokio::test]
async fn test_plugin_lua_mermaid_render_flowchart_shape_cases() -> Result<()> {
    // -- Setup & Fixtures
    let temp = tempfile::tempdir()?;
    let mut engines = HashMap::new();

    // -- Exec & Check
    for (file, count) in [
        ("flowchart-shapes-round.nu", 9),
        ("flowchart-shapes-pointed.nu", 10),
    ] {
        let cases = cases_of(file)?;
        assert_eq!(
            cases.len(),
            count,
            "the case file `{file}` pins {count} cases"
        );
        for case in &cases {
            let card = card_of(&mut engines, temp.path(), case).await?;
            assert_case(&card, case);
        }
    }
    Ok(())
}

// endregion: --- Tests
