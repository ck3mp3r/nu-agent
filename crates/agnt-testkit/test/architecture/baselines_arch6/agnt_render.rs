//! The ARCH-6 rows recorded for `agnt-render`.

pub const ROWS: &[&str] = &[
    "ARCH-6 agnt-render/src/gallery.rs:25: `GallerySample` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/gallery.rs:34: `GallerySnapshot` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/gallery.rs:42: `Gallery` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/plain.rs:17: `PlainBackend` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/highlight.rs:18: `HighlightRequest` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/highlight.rs:24: `SyntaxTokenChannel` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/highlight.rs:39: `HighlightedSpan` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/highlight.rs:322: `highlight_source_tokens` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:47: `DisplayStats` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/markdown/render.rs:19: `project_markdown_to_lines` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/markdown/render.rs:301: `unwrap_single_fenced_block` has no consumer outside `agnt-render`",
];

/// The impl-member rows: a `pub` member on a type this crate surfaces, with no
/// consumer outside it.
pub const MEMBER_ROWS: &[&str] = &[
    "ARCH-6 agnt-render/src/catalog/mod.rs:41: `CURSOR_SLOT_WIDTH` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/catalog/mod.rs:106: `marker` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/catalog/mod.rs:120: `continuation_marker` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/catalog/mod.rs:130: `cursor_slot` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/catalog/mod.rs:206: `with_cursor` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/gallery.rs:50: `WIDTH` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/gallery.rs:53: `samples` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/gallery.rs:225: `snapshots` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/plain.rs:28: `line_count` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/plain.rs:33: `to_text` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:37: `language` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:60: `stats_row` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:190: `has_diff` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:274: `emphasis` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:288: `muted` has no consumer outside `agnt-render`",
    "ARCH-6 agnt-render/src/transcript/ir/mod.rs:352: `single_with_tint` has no consumer outside `agnt-render`",
];
