//! The fit of the summary request's serialization to a model's input budget.
//!
//! These tests pin the budget formula, the block boundaries the fit keeps whole,
//! and the header line that names the blocks it left out.

use super::serialize_support_test::{
    SUMMARY_TOKENS, long_block, long_message, small_budget_spec, unbounded_spec, utf16_len,
};

use crate::conversation::compaction::serialize;
use crate::types::Message;

/// Test result alias per AGENTS.md: tests use `.ok_or("...")?`.
type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// WHEN the serialized slice fits the budget, THEN `serialize::fit` SHALL return
/// the serialization unchanged with rig's `most` semantics.
#[test]
fn test_conversation_compaction_serialize_fit_passes_a_slice_that_fits() -> Result<()> {
    // -- Setup & Fixtures
    let messages = [
        Message::user("first question"),
        Message::assistant("first answer"),
    ];
    let serialized = serialize::serialize_conversation(&messages);

    // -- Exec
    let (bounded, most) = serialize::fit(&messages, &small_budget_spec()?, SUMMARY_TOKENS);
    let (unbounded, unknown) = serialize::fit(&messages, &unbounded_spec()?, SUMMARY_TOKENS);

    // -- Check: a slice that fits is not touched, and `most` is the reply limit
    // only when the spec knows a limit.
    assert_eq!(bounded, serialized);
    assert_eq!(most, Some(1_000), "the reply limit held to the room");
    assert_eq!(unbounded, serialized);
    assert_eq!(unknown, None, "no known limit asks for no reply limit");
    Ok(())
}

/// WHEN a spec with a known input limit is given, THEN the fit budget SHALL match
/// the replicated formula: 27_000 characters for a 20_000-token window.
#[test]
fn test_conversation_compaction_serialize_fit_budget_matches_the_replicated_formula() -> Result<()>
{
    // -- Setup & Fixtures: the serialization is `len(filler) + 32` characters,
    // and both blocks are assistant blocks, so no user text is admitted apart
    // from the budget the formula derives.
    let spec = small_budget_spec()?;
    let at_budget = [
        Message::assistant("x".repeat(26_968)),
        Message::assistant("TAIL"),
    ];
    let over_budget = [
        Message::assistant("x".repeat(26_969)),
        Message::assistant("TAIL"),
    ];
    assert_eq!(
        utf16_len(&serialize::serialize_conversation(&at_budget)),
        27_000
    );
    assert_eq!(
        utf16_len(&serialize::serialize_conversation(&over_budget)),
        27_001
    );

    // -- Exec
    let (kept, _) = serialize::fit(&at_budget, &spec, SUMMARY_TOKENS);
    let (fitted, _) = serialize::fit(&over_budget, &spec, SUMMARY_TOKENS);

    // -- Check
    assert!(
        !kept.contains("left out"),
        "a slice exactly at the budget needs no drop, got: {kept}"
    );
    assert_eq!(
        fitted, "[... 1 older messages were left out of this summary request]\n\n[Assistant]: TAIL",
        "one character over the budget drops the oldest message"
    );
    Ok(())
}

/// WHEN a spec knows no limit, THEN the fit budget SHALL be 400_000 characters
/// and SHALL ask for no reply limit.
#[test]
fn test_conversation_compaction_serialize_fit_without_a_known_limit_allows_400_000_chars()
-> Result<()> {
    // -- Setup & Fixtures
    let spec = unbounded_spec()?;
    let at_budget = [
        Message::assistant("x".repeat(399_968)),
        Message::assistant("TAIL"),
    ];
    let over_budget = [
        Message::assistant("x".repeat(399_969)),
        Message::assistant("TAIL"),
    ];

    // -- Exec
    let (kept, most) = serialize::fit(&at_budget, &spec, SUMMARY_TOKENS);
    let (fitted, _) = serialize::fit(&over_budget, &spec, SUMMARY_TOKENS);

    // -- Check
    assert_eq!(most, None);
    assert!(
        !kept.contains("left out"),
        "a slice exactly at 400_000 characters fits"
    );
    assert!(
        fitted.starts_with("[... 1 older messages were left out of this summary request]"),
        "one character over 400_000 drops the oldest message, got: {}",
        &fitted[..80.min(fitted.len())]
    );
    Ok(())
}

/// WHEN the fit exceeds the budget, THEN it SHALL keep whole newest messages and
/// SHALL name how many older messages it left out.
#[test]
fn test_conversation_compaction_serialize_fit_keeps_whole_newest_messages() -> Result<()> {
    // -- Setup & Fixtures: four blocks of 10_024 characters each against a
    // 27_000-character budget, so the two newest are kept.
    let spec = small_budget_spec()?;
    let messages = [
        long_message(1),
        long_message(2),
        long_message(3),
        long_message(4),
    ];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check: one header naming the two dropped messages, then the two newest
    // blocks verbatim, so no block is cut mid-message.
    assert_eq!(
        fitted,
        format!(
            "[... 2 older messages were left out of this summary request]\n\n{}\n\n{}",
            long_block(3),
            long_block(4)
        )
    );
    Ok(())
}

/// WHEN the newest message alone exceeds the budget, THEN the fit SHALL keep it
/// whole and drop the older ones.
#[test]
fn test_conversation_compaction_serialize_fit_keeps_the_newest_message_whole() -> Result<()> {
    // -- Setup & Fixtures: a 30_000-character newest message against a
    // 27_000-character budget, behind an older assistant message the budget
    // cannot hold too.
    let spec = small_budget_spec()?;
    let newest = Message::assistant(format!("TAILSTART {} TAILEND", "x".repeat(30_000)));
    let messages = [Message::assistant("OLDESTMARK"), newest];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check
    assert!(
        fitted.starts_with("[... 1 older messages were left out of this summary request]"),
        "the older message is named as left out, got: {}",
        &fitted[..80.min(fitted.len())]
    );
    assert!(
        fitted.contains(&format!("TAILSTART {} TAILEND", "x".repeat(30_000))),
        "the newest message is kept whole, not cut"
    );
    assert!(
        !fitted.contains("OLDESTMARK"),
        "the older message is dropped whole"
    );
    Ok(())
}

/// WHEN the slice holds a user text block that the budget has no room for
/// beside the other blocks, THEN `serialize::fit` SHALL keep the user text in
/// its own place and SHALL name the dropped blocks in the header.
#[test]
fn test_conversation_compaction_serialize_fit_keeps_the_user_text_its_block() -> Result<()> {
    // -- Setup & Fixtures: the user's request, then three 10_015-character
    // assistant blocks against a 27_000-character budget, so the newest two fit
    // and the oldest one is left out.
    let spec = small_budget_spec()?;
    let messages = [
        Message::user("ORIGINALREQUEST"),
        Message::assistant(format!("A {}", "x".repeat(10_000))),
        Message::assistant(format!("B {}", "x".repeat(10_000))),
        Message::assistant(format!("C {}", "x".repeat(10_000))),
    ];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check: the header names the one dropped block only, and the user's
    // request stands in its own place ahead of the kept blocks.
    assert_eq!(
        fitted,
        format!(
            "[... 1 older messages were left out of this summary request]\n\n[User]: ORIGINALREQUEST\n\n[Assistant]: B {}\n\n[Assistant]: C {}",
            "x".repeat(10_000),
            "x".repeat(10_000)
        )
    );
    Ok(())
}

/// IF the user text alone exceeds the budget, THEN `serialize::fit` SHALL drop
/// the oldest user blocks behind the header and SHALL keep the newest ones.
#[test]
fn test_conversation_compaction_serialize_fit_drops_the_oldest_user_blocks_over_the_budget()
-> Result<()> {
    // -- Setup & Fixtures: three 10_018-character user blocks against a
    // 27_000-character budget, so the newest two fit.
    let spec = small_budget_spec()?;
    let messages = [
        Message::user(format!("FIRSTUSER {}", "x".repeat(10_000))),
        Message::user(format!("SECONDUSER {}", "x".repeat(10_000))),
        Message::user(format!("THIRDUSER {}", "x".repeat(10_000))),
    ];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check
    assert!(
        fitted.starts_with("[... 1 older messages were left out of this summary request]"),
        "the oldest user block is named as left out, got: {}",
        &fitted[..80.min(fitted.len())]
    );
    assert!(
        !fitted.contains("FIRSTUSER"),
        "the oldest user block is dropped whole"
    );
    assert!(
        fitted.contains(&format!("[User]: SECONDUSER {}", "x".repeat(10_000)))
            && fitted.contains(&format!("[User]: THIRDUSER {}", "x".repeat(10_000))),
        "the newest user blocks are kept whole"
    );
    Ok(())
}

/// WHEN the newest user block alone exceeds the budget, THEN `serialize::fit`
/// SHALL keep it whole and SHALL drop the older user blocks.
#[test]
fn test_conversation_compaction_serialize_fit_keeps_the_newest_user_block_whole() -> Result<()> {
    // -- Setup & Fixtures: a 30_022-character user block against a
    // 27_000-character budget.
    let spec = small_budget_spec()?;
    let newest = format!("NEWESTREQUEST {}", "x".repeat(30_000));
    let messages = [Message::user("OLDERREQUEST"), Message::user(newest.clone())];

    // -- Exec
    let (fitted, _) = serialize::fit(&messages, &spec, SUMMARY_TOKENS);

    // -- Check
    assert!(
        fitted.starts_with("[... 1 older messages were left out of this summary request]"),
        "the older user block is named as left out, got: {}",
        &fitted[..80.min(fitted.len())]
    );
    assert!(
        fitted.contains(&format!("[User]: {newest}")),
        "the newest user block is kept whole, not cut"
    );
    assert!(
        !fitted.contains("OLDERREQUEST"),
        "the older user block is dropped whole"
    );
    Ok(())
}
