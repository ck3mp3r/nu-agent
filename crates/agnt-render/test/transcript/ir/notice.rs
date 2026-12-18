use std::path::Path;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

// region:    --- Fixtures

/// The drawer's notice source: the module that declares `NoticeKind`.
const NOTICE_SOURCE: &str = "src/transcript/ir/mod.rs";

/// The enum whose vocabulary is pinned.
const NOTICE_ENUM: &str = "NoticeKind";

/// The only variant a notice row may carry. A footer warning is transient
/// status-line state, so the drawer has no warning kind and no row to paint one.
const NOTICE_KINDS: [&str; 1] = ["System"];

/// The conversion that would let a record's kind become a row kind. A notice
/// row is persisted system content; a footer warning must never take this path.
const KERNEL_CONVERSION: &str = "From<agnt_kernel::NoticeKind>";

// endregion: --- Fixtures

/// WHEN the drawer's notice vocabulary is read, THE `NoticeKind` enum SHALL
/// declare exactly the `System` variant, THE source SHALL name no warning row,
/// and THE source SHALL carry no conversion from the record's notice kind: a
/// total mapping would have to answer for the transient `Warning`, which would
/// turn a footer warning into a row.
#[test]
fn test_transcript_ir_notice_kind_is_the_single_system_variant() -> Result<()> {
    // -- Setup & Fixtures
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(NOTICE_SOURCE))?;

    // -- Exec
    let variants = enum_variants(&source, NOTICE_ENUM)
        .ok_or("the drawer must declare its notice kind vocabulary")?;

    // -- Check: one variant, and it is the system row.
    assert_eq!(
        variants, NOTICE_KINDS,
        "the drawer's notice kinds must be the system row alone: {variants:?}"
    );

    // -- Check: no conversion from a record's kind exists, and no warning row
    // vocabulary survives in the source that declares the row kinds.
    assert!(
        !source.contains(KERNEL_CONVERSION),
        "no conversion from the record's notice kind may exist"
    );
    assert!(
        !source.contains("Warning"),
        "the notice source must name no warning row: a footer warning is never a row"
    );
    Ok(())
}

// region:    --- Test Support

/// The variant names of the `pub enum <name>` declared in `source`, in
/// declaration order.
///
/// The enum's header, its closing brace, its doc lines, and any attribute lines
/// are not variants; every other line inside the block is, and its first token is
/// the variant's name.
fn enum_variants<'a>(source: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let header = format!("pub enum {name} {{");
    let mut lines = source.lines();
    lines.find(|line| line.trim() == header)?;
    let mut variants = Vec::new();
    for line in lines {
        let text = line.trim();
        if text == "}" {
            break;
        }
        if text.is_empty() || text.starts_with("//") || text.starts_with("#[") {
            continue;
        }
        let variant = text.split(['(', '{', ',', ' ']).next().unwrap_or(text);
        variants.push(variant);
    }
    (!variants.is_empty()).then_some(variants)
}

// endregion: --- Test Support
