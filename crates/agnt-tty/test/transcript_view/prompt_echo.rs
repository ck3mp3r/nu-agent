//! The live prompt echo and the settled prompt block: one prompt, one block.

use agnt_render::Theme;
use agnt_render::ThemeName;
use agnt_render::transcript::entry::FooterFacts;

use crate::renderer::{RenderInput, UiRenderer};
use crate::transcript_view::{TranscriptView, prompt_block_rows};

use super::support::{policy, prompt, stamps};

const WIDTH: usize = 60;
const TEXT: &str = "hello there";

// region:    --- Rows

/// WHEN the loop echoes a prompt whose identity pair it holds, THEN the echo's
/// rows SHALL be the rows the same prompt folds to once its record lands: every
/// row byte for byte, including the footer row, which gains the record's stamp
/// segment and no row.
#[test]
fn test_golden_echo_rows_match_the_settled_block() -> Result<()> {
    // -- Setup & Fixtures: the loop's facts are the record's, less the stamp.
    let stamps = stamps();
    let facts = FooterFacts {
        agent: stamps.agent.clone(),
        model: stamps.model.clone(),
        timestamp_millis: None,
    };

    // -- Exec
    let echo = prompt_block_rows(TEXT, WIDTH, false, &Theme::default(), &facts);
    let settled = settled_rows();

    // -- Check: the frame is the same rows, and every row but the footer is the
    // same bytes.
    assert_eq!(
        echo.len(),
        settled.len(),
        "the settle adds no row under the reader: {echo:?} vs {settled:?}"
    );
    let footer_index = echo.len() - 2;
    for (index, (drawn, folded)) in echo.iter().zip(&settled).enumerate() {
        if index == footer_index {
            continue;
        }
        assert_eq!(drawn, folded, "row {index} is the same bytes");
    }
    let echo_footer = echo.get(footer_index).ok_or("the echo's footer row")?;
    let settled_footer = settled.get(footer_index).ok_or("the settled footer row")?;

    // -- Check: the settled footer is the echo's, plus the record's own stamp.
    let echo_text = footer_text(echo_footer);
    let settled_text = footer_text(settled_footer);
    assert!(
        settled_text.starts_with(echo_text),
        "the settled footer states the echo's segments: {settled_text:?} vs {echo_text:?}"
    );
    assert!(
        settled_text.len() > echo_text.len(),
        "the record's stamp is the only added segment: {settled_text:?}"
    );
    assert_eq!(
        echo_text.matches(" · ").count(),
        1,
        "the echo states the identity pair alone: {echo_text:?}"
    );
    Ok(())
}

/// WHEN the loop holds no identity at all, THEN the echo SHALL draw footerless:
/// the composition's absent-fact rule, not a second shape.
#[test]
fn test_golden_echo_without_facts_draws_footerless() -> Result<()> {
    // -- Exec
    let echo = prompt_block_rows(
        TEXT,
        WIDTH,
        false,
        &Theme::default(),
        &FooterFacts::default(),
    );

    // -- Check: the block's own two margins and its prose between them — no
    // footer, and no row the drawer adds.
    assert_eq!(
        echo,
        ["╎ ".to_string(), format!("╎ {TEXT}"), "╎ ".to_string()],
        "no facts, no footer: {echo:?}"
    );
    Ok(())
}

// endregion: --- Rows

// region:    --- Box

/// WHEN the loop echoes a prompt with colours on, THEN the echo SHALL compose the
/// box the pane draws for the block: its own top margin, the prose, the margin row
/// and the stamp row, and its own bottom margin — every row on the user surface
/// under the block's rail, wherever the block stands in the list.
#[test]
fn test_golden_echo_composes_the_block_the_pane_draws() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::from(&ThemeName::CatppuccinMocha.resolve());
    let surface = format!(
        "48;2;{};{};{}",
        theme.user_surface.r, theme.user_surface.g, theme.user_surface.b
    );
    let stamps = stamps();
    let facts = FooterFacts {
        agent: stamps.agent.clone(),
        model: stamps.model.clone(),
        timestamp_millis: None,
    };

    // -- Exec
    let echo = prompt_block_rows(TEXT, WIDTH, true, &theme, &facts);

    // -- Check: the block's five rows, and nothing above or below it.
    assert_eq!(echo.len(), 5, "the box alone: {echo:?}");
    assert!(
        !echo.first().is_some_and(|row| row.contains(TEXT)),
        "the block's top margin carries no word: {echo:?}"
    );
    for (index, row) in echo.iter().enumerate() {
        assert!(
            row.contains(&surface),
            "row {index} sits on the user surface: {row:?}"
        );
        assert!(
            row.contains('╎'),
            "row {index} keeps the block's rail: {row:?}"
        );
    }
    Ok(())
}

// endregion: --- Box

// region:    --- Support

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// The rows the same prompt draws once its record folds: the frame a transcript
/// view paints for the one user entry.
fn settled_rows() -> Vec<String> {
    let mut view = TranscriptView::new(std::io::sink(), WIDTH, false, policy(), Theme::default());
    view.draw(RenderInput::Record(&prompt(TEXT)));
    view.rows()
}

/// A footer row's own composition: the lane's rail and the right-alignment
/// padding removed, so the segments themselves are what is compared.
fn footer_text(row: &str) -> &str {
    row.trim_start_matches(['╎', ' ']).trim_end()
}

// endregion: --- Support
