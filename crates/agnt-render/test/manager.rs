use crate::planner::EntryFamily;
use crate::transcript::entry::{BannerEntry, TranscriptEntry};
use crate::transcript::manager::TranscriptManager;

// ---------------------------------------------------------------------------
// The pair table
// ---------------------------------------------------------------------------

/// Every pair of families the rules can be asked about, with the bare rows the
/// table owes it: how many, and none of them a component's own margin.
///
/// The predecessor's banding is what the table reads: a banded card closes on its
/// own band edge and owes one bare row after it, whatever follows, while a bare
/// call opens onto the next call flush.
#[test]
fn test_manager_between_pairs_table() {
    use EntryFamily::{Assistant, Banner, Notice, Reasoning, Task, Tool, ToolCard, User};

    // -- Setup & Fixtures
    let cases: [(EntryFamily, EntryFamily, usize); 64] = [
        (Tool, Tool, 0),
        (Tool, ToolCard, 0),
        (Tool, User, 1),
        (Tool, Assistant, 1),
        (Tool, Task, 2),
        (Tool, Notice, 2),
        (Tool, Banner, 2),
        (Tool, Reasoning, 1),
        (ToolCard, Tool, 1),
        (ToolCard, ToolCard, 1),
        (ToolCard, User, 1),
        (ToolCard, Assistant, 1),
        (ToolCard, Task, 2),
        (ToolCard, Notice, 2),
        (ToolCard, Banner, 2),
        (ToolCard, Reasoning, 1),
        (User, Tool, 1),
        (User, ToolCard, 1),
        (User, User, 0),
        (User, Assistant, 1),
        (User, Task, 1),
        (User, Notice, 1),
        (User, Banner, 1),
        (User, Reasoning, 1),
        (Assistant, Tool, 1),
        (Assistant, ToolCard, 1),
        (Assistant, User, 1),
        (Assistant, Assistant, 2),
        (Assistant, Task, 2),
        (Assistant, Notice, 2),
        (Assistant, Banner, 2),
        (Assistant, Reasoning, 1),
        (Task, Tool, 2),
        (Task, ToolCard, 2),
        (Task, User, 1),
        (Task, Assistant, 2),
        (Task, Task, 2),
        (Task, Notice, 2),
        (Task, Banner, 2),
        (Task, Reasoning, 1),
        (Notice, Tool, 2),
        (Notice, ToolCard, 2),
        (Notice, User, 1),
        (Notice, Assistant, 2),
        (Notice, Task, 2),
        (Notice, Notice, 2),
        (Notice, Banner, 2),
        (Notice, Reasoning, 1),
        (Banner, Tool, 2),
        (Banner, ToolCard, 2),
        (Banner, User, 1),
        (Banner, Assistant, 2),
        (Banner, Task, 2),
        (Banner, Notice, 2),
        (Banner, Banner, 2),
        (Banner, Reasoning, 1),
        (Reasoning, Tool, 1),
        (Reasoning, ToolCard, 1),
        (Reasoning, User, 0),
        (Reasoning, Assistant, 1),
        (Reasoning, Task, 1),
        (Reasoning, Notice, 1),
        (Reasoning, Banner, 1),
        (Reasoning, Reasoning, 1),
    ];

    // -- Exec & Check
    for (above, below, expected) in cases {
        assert_eq!(
            TranscriptManager::between(above, below).len(),
            expected,
            "spacers {above:?} -> {below:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// What an entry closes with, and what a frame closes on
// ---------------------------------------------------------------------------

/// No family closes with a manager row: a block's close is its own margin, a row
/// of its own stream.
#[test]
fn test_manager_trailing_rule_table() {
    // -- Setup & Fixtures
    let families = [
        EntryFamily::User,
        EntryFamily::Assistant,
        EntryFamily::Tool,
        EntryFamily::ToolCard,
        EntryFamily::Task,
        EntryFamily::Reasoning,
        EntryFamily::Notice,
        EntryFamily::Banner,
    ];

    // -- Exec & Check
    for family in families {
        assert!(
            TranscriptManager::trailing(family).is_empty(),
            "trailing {family:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// The fold ordinal
// ---------------------------------------------------------------------------

/// The same record claimed twice at the same ordinal folds once: the second claim
/// answers nothing, the ordinal does not move, and no item is added.
#[test]
fn test_manager_apply_same_ordinal_folds_nothing() {
    // -- Setup & Fixtures
    let mut manager = TranscriptManager::default();

    // -- Exec
    let first = manager.apply(1);
    manager.append(banner("note"));
    let second = manager.apply(1);

    // -- Check
    assert!(first, "the first claim of a record folds it");
    assert!(!second, "a record already held folds nothing");
    assert_eq!(manager.applied(), 1);
    assert_eq!(manager.entries().count(), 1);
}

/// The ordinal counts records the fold has consumed, never item positions: one
/// record can yield several items, and its ordinal names none of them.
#[test]
fn test_manager_ordinal_is_not_an_item_position() {
    // -- Setup & Fixtures
    let mut manager = TranscriptManager::default();

    // -- Exec
    assert!(manager.apply(1));
    let first = manager.append(banner("note"));
    let second = manager.append(banner("note"));

    // -- Check
    assert_eq!(first, 0);
    assert_eq!(second, 1);
    assert_eq!(manager.applied(), 1, "one record, two items");
    assert_eq!(manager.entries().count(), 2);
}

/// A record later in the stream advances the ordinal and keeps what the earlier
/// one yielded.
#[test]
fn test_manager_apply_advances_the_ordinal() {
    // -- Setup & Fixtures
    let mut manager = TranscriptManager::default();
    manager.apply(1);
    manager.append(banner("note"));

    // -- Exec
    let folded = manager.apply(2);

    // -- Check
    assert!(folded);
    assert_eq!(manager.applied(), 2);
    assert_eq!(manager.entries().count(), 1);
}

/// A record the drawer rewrites in place leaves the list shorter from the item it
/// named, and the ordinal is untouched: the record is still held.
#[test]
fn test_manager_truncate_drops_from_the_named_item() {
    // -- Setup & Fixtures
    let mut manager = TranscriptManager::default();
    manager.apply(1);
    manager.append(banner("note"));
    manager.append(banner("note"));
    manager.append(banner("note"));

    // -- Exec
    manager.truncate(1);

    // -- Check
    assert_eq!(manager.entries().count(), 1);
    assert_eq!(manager.applied(), 1);
}

// ---------------------------------------------------------------------------
// The entries
// ---------------------------------------------------------------------------

/// An entry keeps what it was given: the manager hands back the entry a record
/// folded, in fold order.
#[test]
fn test_manager_entries_keep_their_records() {
    // -- Setup & Fixtures
    let mut manager = TranscriptManager::default();

    // -- Exec
    manager.apply(1);
    manager.append(banner("first"));
    manager.append(banner("second"));

    // -- Check
    let texts: Vec<&str> = manager
        .entries()
        .filter_map(|entry| match entry {
            TranscriptEntry::Banner(banner) => Some(banner.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["first", "second"]);
}

/// The drawer updates an entry in place through the position it was given, and the
/// update folds no record.
#[test]
fn test_manager_entry_mut_updates_in_place() -> Result<()> {
    // -- Setup & Fixtures
    let mut manager = TranscriptManager::default();
    manager.apply(1);
    manager.append(banner("before"));

    // -- Exec
    let Some(TranscriptEntry::Banner(entry)) = manager.entry_mut(0) else {
        return Err("the entry at position zero is the banner".into());
    };
    entry.text = "after".to_string();

    // -- Check
    let Some(TranscriptEntry::Banner(entry)) = manager.entry(0) else {
        return Err("the entry at position zero is the banner".into());
    };
    assert_eq!(entry.text, "after");
    assert_eq!(manager.applied(), 1);
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

/// One banner entry: the record a test folds when it only needs an entry there.
fn banner(text: &str) -> TranscriptEntry {
    TranscriptEntry::Banner(BannerEntry {
        text: text.to_string(),
    })
}

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;
