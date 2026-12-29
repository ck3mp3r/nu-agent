use crate::Theme;
use crate::catalog::{LaneKind, LaneLine};
use crate::transcript::entry::{
    BannerEntry, MessageEntry, NoticeEntry, TaskEntry, ToolEntry, TranscriptEntry,
};
use crate::transcript::ir::{
    ContentKind, Display, DisplaySection, DisplayStats, MessageRole, NoticeKind, RowSurface,
    StyleHint,
};
use crate::transcript::renderer::ItemStatus;

// ---------------------------------------------------------------------------
// LaneLine
// ---------------------------------------------------------------------------

/// Every entry family maps onto its lane: the user rail, the tool marker, the
/// notice markers, the blank prose lane, and the banner lane.
#[test]
fn test_catalog_lane_kind_of_entry_classifies_every_family() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (message_entry(MessageRole::User), LaneKind::User),
        (message_entry(MessageRole::Assistant), LaneKind::Assistant),
        (tool_entry(), LaneKind::Tool),
        (task_entry(), LaneKind::Compaction),
        (notice_entry(NoticeKind::System), LaneKind::System),
        (banner_entry(), LaneKind::Banner),
    ];

    // -- Exec & Check
    for (entry, expected) in cases {
        assert_eq!(LaneKind::of_entry(&entry), expected);
    }
    Ok(())
}

/// WHEN a notice row reaches the lane, THE lane SHALL be the system lane: a notice
/// row is a system line, and a footer warning is never a row at all.
#[test]
fn test_catalog_lane_kind_of_notice_is_the_system_lane() -> Result<()> {
    // -- Exec & Check
    assert_eq!(
        LaneKind::of_notice(NoticeKind::System),
        LaneKind::System,
        "a notice row is a system line"
    );
    Ok(())
}

/// The lane prefix: the tool, notice, and banner lanes reserve a cursor slot
/// ahead of their marker; the user rail and prose lanes reserve the marker
/// slot alone.
#[test]
fn test_catalog_lane_line_prefix_widths_and_glyphs() -> Result<()> {
    // -- Setup & Fixtures
    let cases = [
        (LaneKind::User, "", 2),
        (LaneKind::Assistant, "", 2),
        (LaneKind::Tool, "  ", 4),
        (LaneKind::Compaction, "  ", 4),
        (LaneKind::System, "  ", 4),
        (LaneKind::Banner, "  ", 4),
    ];

    // -- Exec & Check
    for (kind, slot, width) in cases {
        let line = LaneLine::new(kind);
        assert_eq!(line.prefix_width(), width, "{kind:?} prefix width");
        assert_eq!(
            line.head(None, false).gutter(),
            format!("{slot}{}", kind.marker()),
            "{kind:?} row-0 prefix"
        );
        assert_eq!(
            line.head(None, true).gutter(),
            format!("{slot}{}", kind.continuation_marker()),
            "{kind:?} continuation prefix"
        );
    }
    Ok(())
}

/// The user rail stays on every row; the tool lane keeps only its cursor slot
/// on continuation rows.
#[test]
fn test_catalog_lane_line_user_rail_survives_continuation() -> Result<()> {
    // -- Setup & Fixtures
    let user = LaneLine::new(LaneKind::User);
    let tool = LaneLine::new(LaneKind::Tool);

    // -- Exec & Check
    assert_eq!(user.head(None, false).text(), "╎ ");
    assert_eq!(user.head(None, true).text(), "╎ ");
    assert_eq!(tool.head(None, false).text(), "  ⚙ ");
    assert_eq!(tool.head(None, true).text(), "    ");
    Ok(())
}

/// The cursor slot paints `> ` on the row it marks and blank everywhere else.
#[test]
fn test_catalog_lane_line_cursor_slot_marks_row_zero_only() -> Result<()> {
    // -- Setup & Fixtures
    let line = LaneLine::new(LaneKind::Tool).with_cursor();

    // -- Exec & Check
    assert_eq!(line.head(None, false).text(), "> ⚙ ");
    assert_eq!(
        line.head(None, true).text(),
        "    ",
        "continuations blank the cursor"
    );
    assert_eq!(line.prefix_width(), 4, "the cursor never widens the lane");
    Ok(())
}

// ---------------------------------------------------------------------------
// RowHead
// ---------------------------------------------------------------------------

/// WHEN a lane's row carries a status, THE head SHALL draw the glyph after the
/// gutter on row 0 and blank it on every continuation row.
#[test]
fn test_catalog_row_head_draws_the_status_after_the_gutter() -> Result<()> {
    // -- Setup & Fixtures
    let tool = LaneLine::new(LaneKind::Tool);
    let notice = LaneLine::new(LaneKind::System);

    // -- Exec & Check
    let done = tool.head(Some("✓"), false);
    assert_eq!(done.gutter(), "  ⚙ ");
    assert_eq!(done.leading(), "✓ ");
    assert_eq!(done.text(), "  ⚙ ✓ ");
    assert_eq!(tool.head(Some("✓"), true).text(), "    ");
    assert_eq!(notice.head(None, false).text(), "  · ");
    assert_eq!(notice.head(None, false).leading(), "");
    Ok(())
}

// ---------------------------------------------------------------------------
// Marker inks
// ---------------------------------------------------------------------------

/// WHEN a lane's row-0 head is read, EACH lane's marker SHALL name its own accent
/// and the rail's one dim: this is the inventory both surfaces translate, so a lane
/// cannot be dim on one surface and bright on the other.
#[test]
fn test_catalog_marker_ink_inventory_names_every_lane_answer() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::default();
    let cases = [
        (LaneKind::User, StyleHint::MarkerUser, theme.user_accent),
        (LaneKind::Tool, StyleHint::MarkerTool, theme.accent),
        (LaneKind::Compaction, StyleHint::MarkerMuted, theme.muted),
        (LaneKind::Assistant, StyleHint::MarkerMuted, theme.muted),
        (LaneKind::Reasoning, StyleHint::MarkerMuted, theme.muted),
        (LaneKind::System, StyleHint::MarkerNotice, theme.notice),
        (LaneKind::Banner, StyleHint::MarkerBanner, theme.banner),
    ];

    // -- Exec & Check
    for (lane, role, slot) in cases {
        let head = LaneLine::new(lane).head(None, false);
        assert_eq!(head.marker_hint, role, "{lane:?} names its marker accent");
        let ink = head.marker_hint.ink(&theme, theme.text);
        assert_eq!(
            ink.fg, slot,
            "{lane:?} paints its marker in the lane accent"
        );
        assert!(ink.dim, "{lane:?} wears the rail's dim");
        assert!(
            !ink.bold && !ink.italic && !ink.underline,
            "{lane:?} wears no modifier but the dim: {ink:?}"
        );
    }
    Ok(())
}

/// WHEN a row continues a lane, THEN only the glyph the row still draws SHALL wear
/// the rail's dim: the user rail keeps its marker on every row, and every other
/// lane's blank slot has no glyph on it to dim.
#[test]
fn test_catalog_continuation_marker_ink_follows_the_glyph() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::default();

    // -- Exec & Check
    for lane in [
        LaneKind::User,
        LaneKind::Tool,
        LaneKind::Compaction,
        LaneKind::Assistant,
        LaneKind::Reasoning,
        LaneKind::System,
        LaneKind::Banner,
    ] {
        let head = LaneLine::new(lane).head(None, true);
        let ink = head.marker_hint.ink(&theme, theme.text);
        if head.marker.trim().is_empty() {
            assert!(!ink.dim, "{lane:?} blanks its marker, so it dims nothing");
            continue;
        }
        assert_eq!(
            head.marker.trim(),
            "╎",
            "the user rail is the one lane that keeps its glyph: {lane:?}"
        );
        assert!(ink.dim, "the user rail wears its dim on every row");
        assert_eq!(ink.fg, theme.user_accent, "the rail keeps the lane accent");
    }
    Ok(())
}

/// WHEN a text role is resolved, THEN no span of it SHALL carry a dim: the rail's
/// dim belongs to the marker, and a dimmed `Meta` or `Muted` would dim the entry's
/// own words instead.
#[test]
fn test_catalog_text_roles_stay_dim_free() -> Result<()> {
    // -- Setup & Fixtures
    let theme = Theme::default();
    let roles = [
        StyleHint::Normal,
        StyleHint::Emphasis,
        StyleHint::Meta,
        StyleHint::Muted,
        StyleHint::RoleUser,
        StyleHint::RoleTool,
        StyleHint::RoleNotice,
        StyleHint::Banner,
    ];

    // -- Exec & Check
    for role in roles {
        let ink = role.ink(&theme, theme.text);
        assert!(!ink.dim, "{role:?} is a word, not a rail: {ink:?}");
    }
    Ok(())
}

/// WHEN a head paints itself, THEN its whole gutter SHALL be one span in the
/// marker's ink: the indent, the cursor slot and the glyph are one rail, so a
/// surface that paints the gutter paints every column of it in the marker's ink.
#[test]
fn test_catalog_head_gutter_is_one_marker_span() -> Result<()> {
    // -- Setup & Fixtures
    let tool = LaneLine::new(LaneKind::Tool).with_cursor();

    // -- Exec
    let head = tool.head(Some("✓"), false);
    let spans = head.spans();

    // -- Check
    let gutter = spans.first().ok_or("the head opens on its gutter")?;
    assert_eq!(gutter.text, head.gutter(), "the gutter is one span");
    assert_eq!(
        gutter.hint, head.marker_hint,
        "the gutter wears the marker ink"
    );
    let glyph = spans.get(1).ok_or("the head carries its status glyph")?;
    assert_eq!(glyph.text, "✓", "the status cell follows the gutter");
    Ok(())
}

/// WHEN a row is centered, THE head SHALL shift right so the head and the
/// content together center in the width.
#[test]
fn test_catalog_row_head_centers_with_its_content() -> Result<()> {
    // -- Setup & Fixtures
    let banner = LaneLine::new(LaneKind::Banner);

    // -- Exec & Check
    let head = banner.centered_head(None, false, 4, 20);
    assert_eq!(head.indent, 6, "(20 - (4 + 4)) / 2");
    assert_eq!(head.text(), "          ");
    assert_eq!(banner.centered_head(None, false, 20, 20).indent, 0);
    Ok(())
}

/// WHEN the pane is narrower than the lane's own columns, THE budget SHALL keep
/// one column of content rather than underflow.
#[test]
fn test_catalog_lane_content_budget_keeps_one_column() -> Result<()> {
    // -- Setup & Fixtures
    let tool = LaneKind::Tool;
    let user = LaneKind::User;

    // -- Exec & Check
    assert_eq!(tool.content_budget(80), 72, "80 - 4 - 2 - 2");
    assert_eq!(user.content_budget(80), 76, "80 - 2 - 2");
    assert_eq!(tool.content_budget(1), 1, "never zero columns");
    Ok(())
}

// ---------------------------------------------------------------------------
// StatRow
// ---------------------------------------------------------------------------

/// The stats row carries the display's stats as data, and the display's own
/// formatter draws the line — or nothing when the stats carry no value.
#[test]
fn test_catalog_stat_row_renders_formatted_stats() -> Result<()> {
    // -- Setup & Fixtures
    let stats = DisplayStats {
        files_changed: Some(1),
        insertions: Some(2),
        deletions: Some(0),
        ..DisplayStats::default()
    };

    // -- Exec
    let line = stats.stats_row();
    let empty = DisplayStats::default().stats_row();

    // -- Check
    assert_eq!(line.as_deref(), Some("files=1 +2 -0"));
    assert_eq!(empty, None, "stats with no value draw no row");
    Ok(())
}

// ---------------------------------------------------------------------------
// The projection's surfaces
// ---------------------------------------------------------------------------

/// WHEN a display bands, THEN every row of its projection SHALL name the code
/// surface, and a display of plain sections SHALL name none: the band rule
/// decides the surface, and the drawer only paints it.
#[test]
fn test_catalog_project_lines_names_the_band_surface() -> Result<()> {
    // -- Setup & Fixtures
    let banded = display(vec![DisplaySection {
        label: Some("a.rs".to_string()),
        kind: ContentKind::Diff {
            language: "diff".to_string(),
            path: "a.rs".to_string(),
        },
        content: "@@ -1 +1 @@\n-old\n+new".to_string(),
        stats: None,
    }]);
    let prose = display(vec![DisplaySection {
        label: None,
        kind: ContentKind::Plain,
        content: "a plain sentence".to_string(),
        stats: None,
    }]);

    // -- Exec & Check
    let rows = banded.project_lines();
    assert!(!rows.is_empty(), "the band projects rows");
    for row in &rows {
        assert_eq!(row.surface, Some(RowSurface::Code), "{row:?}");
    }
    for row in prose.project_lines() {
        assert_eq!(row.surface, None, "{row:?}");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Test Support
// ---------------------------------------------------------------------------

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

fn message_entry(role: MessageRole) -> TranscriptEntry {
    TranscriptEntry::Message(MessageEntry {
        role,
        markdown: "hi".to_string(),
        timestamp_millis: None,
        model: None,
        agent: None,
    })
}

fn tool_entry() -> TranscriptEntry {
    TranscriptEntry::Tool(ToolEntry {
        call: agnt_kernel::ToolCall::new(
            crate::transcript::ir::ToolName("read".to_string()),
            agnt_kernel::ToolSource::Unknown,
            r#"{"path":"a.rs"}"#,
        ),
        preview: None,
        result: None,
        status: ItemStatus::Done,
        elapsed_millis: None,
        requested_seconds: None,
    })
}

fn task_entry() -> TranscriptEntry {
    TranscriptEntry::Task(TaskEntry {
        name: "Compaction".to_string(),
        summary: "auto".to_string(),
        status: ItemStatus::Done,
    })
}

fn notice_entry(kind: NoticeKind) -> TranscriptEntry {
    TranscriptEntry::Notice(NoticeEntry {
        kind,
        text: "notice".to_string(),
    })
}

fn banner_entry() -> TranscriptEntry {
    TranscriptEntry::Banner(BannerEntry {
        text: "banner".to_string(),
    })
}

/// One display over `sections`, with no title of its own.
fn display(sections: Vec<DisplaySection>) -> Display {
    Display {
        title: None,
        sections,
    }
}
