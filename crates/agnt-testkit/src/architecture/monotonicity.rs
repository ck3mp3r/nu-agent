//! The ledger direction: a recorded baseline only ever shrinks.
//!
//! The ratchet's other half. [`assert_matches_baseline`] compares a measured set
//! to its record in both directions, so a fresh violation fails — but a record
//! that grows passes, because the measurement grew with it. A developer who adds
//! surface and records its row in the same commit walks through that hole. This
//! check closes it: the rows the tree records are compared to the rows the
//! branch point recorded, and a row the branch point did not hold is growth.
//!
//! Both ledger shapes — the per-crate `ROWS`/`MEMBER_ROWS` files and the
//! assertion-indexed `BASELINES` table — take one rule. A row is
//! `… <source>:<line>: …`, and the line drifts legitimately when code above the
//! site moves, so [`ledger_key`] strips the first `:<digits>:` segment and the
//! remainder is the key. The census index (`baselines_arch6/mod.rs`) is the
//! crate list, not a ledger: it records no rows of its own, so it is never read
//! as one.
//!
//! Five exemptions, and no sixth; the driver states the four structural ones in
//! its failure and names the ruling of the fifth when the record admitted a row:
//!
//! - The ledger file is absent at the branch point. A new crate's first census
//!   has no base to grow from, and a renamed file's rows reappear under a path
//!   the branch point never held — the old path's disappearance is the shrink
//!   half.
//! - The branch changes the walk. A re-measure re-records rows, and the branch
//!   that changes the walk's own sources is the branch allowed to. The exemption
//!   is all-or-nothing: one touched file under the walk exempts every ledger,
//!   not only the crates the change re-measured.
//! - The same source file gave up a key in the same comparison. A type renamed
//!   in place, or a row moved within its file, is a rename, not growth.
//! - The same row changed source file in the same comparison. A file split moves
//!   a recorded site into a submodule without moving the item, so the row keeps
//!   its item and its claim and only the path before the colon changes. A key
//!   whose detail a given-up key of the same ledger already carried is that row
//!   relocated, not growth.
//! - A recorded sanction admits the row, by exact key. [`SANCTIONED_GROWTH`]
//!   names the ledger file and the full [`ledger_key`] of a row a ruling places
//!   in it, and it admits nothing else: a key one character away from the
//!   recorded one, and the recorded key in another ledger file, are both growth.
//!   Editing the record is editing the walk, which the exemption above already
//!   exempts, so the review side's normalized ledger diff stays the human check
//!   on the sanction.
//!
//! Accepted limits, bound for bound:
//!
//! - A drain and a growth that land in one source file can pass as a swap. This
//!   check catches net growth; the review side's normalized baseline diff
//!   catches a swap that nets to zero.
//! - Two rows in one file that differ only in line number collapse to one key,
//!   so a second declaration of an already-recorded name in the same file is
//!   not growth.
//! - The comparison is per ledger file, so a row that moves between two ledger
//!   files is growth in the destination file.
//! - A drain and a growth that carry the same detail in one ledger can pass as a
//!   cross-file move, as one in the same file can pass as a rename. Only the
//!   detail is paired, not the count: two rows that keep the same item and claim
//!   are one row's shape, and the walk reports each site it finds.
//!
//! [`assert_matches_baseline`]: crate::architecture::assert_matches_baseline
//!
//! The check takes injected inputs and runs no process. The git reader lives in
//! `test/architecture/monotonicity/` — the suite's one sanctioned git reader,
//! stated in the module contract of [`crate::architecture`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

// region:    --- Types

/// One ledger file and the rows it records, as the file writes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    file: String,
    rows: Vec<String>,
}

/// One ledger file the working tree records more keys in than the branch point
/// did: the file, and the keys it added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Growth {
    file: String,
    rows: Vec<String>,
}

/// The three facts a driver probes from git before it compares a ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerProbe {
    /// Whether git runs in this checkout at all.
    pub git: bool,
    /// Whether the checkout is shallow.
    pub shallow: bool,
    /// Whether a `main` ref exists to compare against.
    pub main: bool,
}

/// One ruling that admits a row into one ledger: the ledger file, the full
/// [`ledger_key`] of each row it admits, and the ruling that admits them.
///
/// The record is content-exact. It consumes the key it names and nothing else,
/// so an added row one character away from a recorded key, or a recorded key in
/// another ledger file, is still growth. The fields are private and there is no
/// constructor: a sanction is written in [`SANCTIONED_GROWTH`] or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SanctionedGrowth {
    file: &'static str,
    keys: &'static [&'static str],
    ruling: &'static str,
}

/// The direction verdict: the growth no exemption consumed, and the rulings
/// whose recorded keys the comparison admitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Direction {
    growth: Vec<Growth>,
    consumed: Vec<&'static str>,
}

// endregion: --- Types

// region:    --- Display

impl fmt::Display for Growth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} grew by {} row(s)", self.file, self.rows.len())?;
        for row in &self.rows {
            write!(f, "\n    {row}")?;
        }
        Ok(())
    }
}

// endregion: --- Display

// region:    --- Record

/// The growth a ruling admits, one entry per ledger file.
///
/// Each entry names the ledger file, the full [`ledger_key`] of every row the
/// ruling places in that file, and the ruling. The keys are content-exact, so
/// the record consumes what it names and reports everything else.
pub const SANCTIONED_GROWTH: &[SanctionedGrowth] = &[
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_a2a.rs",
        keys: &["ARCH-6 agnt-a2a/src/error.rs: `IdentityKind` has no consumer outside `agnt-a2a`"],
        ruling: "user-ordered identifier-binding surface, task 7ecec7c2, 2026-12-04",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_runtime.rs",
        keys: &[
            "ARCH-6 agnt-runtime/src/orchestrator/external.rs: `BindingRefusal` has no consumer outside `agnt-runtime`",
        ],
        ruling: "user-ordered identifier-binding surface, task 7ecec7c2, 2026-12-04",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_runtime.rs",
        keys: &[
            "ARCH-6 agnt-runtime/src/tools/fs/core/range.rs: `plan_line_range_edit` has no consumer outside `agnt-runtime`",
            "ARCH-6 agnt-runtime/src/tools/fs/core/range.rs: `apply_line_range_edit` has no consumer outside `agnt-runtime`",
            "ARCH-6 agnt-runtime/src/tools/fs/core/types.rs: `LineRange` has no consumer outside `agnt-runtime`",
        ],
        ruling: "user-ordered line-range edit form, task 60324ae7, 2026-12-11",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_storage.rs",
        keys: &[
            "ARCH-6 agnt-storage/src/transcript/record.rs: `TranscriptStamp` has no consumer outside `agnt-storage`",
            "ARCH-6 agnt-storage/src/transcript/record.rs: `with_turn_seq` has no consumer outside `agnt-storage`",
        ],
        ruling: "user-ruled §8 fold home, task 4fbe00da, slice 43f53c9f: the fold moved into `agnt-storage`, so the row family's payload vocabulary has no consumer outside the store",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_storage.rs",
        keys: &[
            "ARCH-6 agnt-storage/src/transcript/record.rs: `TranscriptRow` has no consumer outside `agnt-storage`",
            "ARCH-6 agnt-storage/src/transcript/record.rs: `session` has no consumer outside `agnt-storage`",
            "ARCH-6 agnt-storage/src/transcript/record.rs: `turn_seq` has no consumer outside `agnt-storage`",
            "ARCH-6 agnt-storage/src/transcript/record.rs: `row` has no consumer outside `agnt-storage`",
        ],
        ruling: "user-ruled §8 fold home, task 4fbe00da, slice 424c2f07: the runtime reload consumes the store's row projection rather than the rows, so the row family and its accessors have no consumer outside the store that owns them",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_runtime.rs",
        keys: &[
            "ARCH-6 agnt-runtime/src/tools/mcp/client.rs: `McpToolDefinition` has no consumer outside `agnt-runtime`",
            "ARCH-6 agnt-runtime/src/conversation/state/provider.rs: `client` has no consumer outside `agnt-runtime`",
        ],
        ruling: "user-ruled ACP startup deferral, task 459d08fe, 2026-12-21: `McpToolDefinition` stays `pub` because `McpRuntime::discovered_tools()` returns it and `McpToolRegistry::from_tools` binds it, while its cross-crate consumers use the values without naming the type; the `client` row is a bridge only, and shrinks when task 46faf1c2 removes the test-only accessor",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_runtime.rs",
        keys: &[
            "ARCH-6 agnt-runtime/src/catalog.rs: `list_skills` has no consumer outside `agnt-runtime`",
        ],
        ruling: "user-ruled skill-catalog refresh delivery, task 4744ef66, 2026-12-27: user-approved necessary/SOLID growth — `RefreshSkillCatalogResult` is `UiRequest::RefreshSkillCatalog`'s reply payload and `list_skills` the `PickerCatalog` reader that answers it; the consuming TUI surface is task 7cd15560, the rows stay until it consumes them, and then drain. Drained 2026-12-28 by task 7cd15560: the TUI consumes `RefreshSkillCatalogResult`, so its row is gone from the ledger; `list_skills` stays, its only consumer lies inside `agnt-runtime`",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_tui.rs",
        keys: &[
            "ARCH-6 agnt-tui/src/state/picker/replies.rs: `take_next_model_picker_refresh_request` has no consumer outside `agnt-tui`",
        ],
        ruling: "user-ruled models-picker refresh, task 5dbb01c5, 2026-12-28: the take helper is the third member of the session/agent pair (replies.rs:33-54); it drains when a later task consumes it",
    },
    SanctionedGrowth {
        file: "crates/agnt-testkit/test/architecture/baselines_arch6/agnt_render.rs",
        keys: &[
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_TITLE` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_HEADER` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_CONTROLS_LINE` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_EMPTY_STATE` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_ACTION_ALLOW` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_ACTION_ASK` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_ACTION_DENY` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_VISIBLE_SHOWN` has no consumer outside `agnt-render`",
            "ARCH-6 agnt-render/src/catalog/panel.rs: `TOOLS_VISIBLE_HIDDEN` has no consumer outside `agnt-render`",
        ],
        ruling: "user-ruled tools-panel shared vocabulary, task 7a707588, 2026-12-28: user-approved necessary/SOLID growth — the nine `TOOLS_*` words are the panel vocabulary `agnt-render/src/catalog/panel.rs` owns, so they have no consumer outside `agnt-render` until the drawer siblings map them; the rows drain when drawer tasks 422544d1 and 6049db3a consume the constants. Drained 2026-12-28 by task 422544d1: the TUI drawer consumes all nine constants — the title, the header, the controls line, the empty state, the three action words, and the two visibility words — so the nine rows are gone from the ledger",
    },
];

// endregion: --- Record

// region:    --- Functions

/// WHEN a ledger key is in the working tree and not at the branch point, THEN
/// the ledger SHALL be reported as grown, unless the walk changed, the ledger
/// file is absent at the branch point, the same source file gave up a key, a key
/// of the same detail left another source file, or `sanctioned` records the key
/// for that ledger file.
pub fn ledger_growth(
    base: &[Ledger],
    tree: &[Ledger],
    walk_changed: bool,
    sanctioned: &[SanctionedGrowth],
) -> Direction {
    if walk_changed {
        return Direction::default();
    }
    let base: BTreeMap<&str, BTreeSet<String>> = base
        .iter()
        .map(|ledger| (ledger.file(), keys(&ledger.rows)))
        .collect();
    let mut growth = Vec::new();
    let mut consumed = BTreeSet::new();
    for ledger in tree {
        let Some(recorded) = base.get(ledger.file()) else {
            continue;
        };
        let current = keys(&ledger.rows);
        let removed = recorded.difference(&current);
        let given_up = files(removed.clone());
        let moved = details(removed);
        let mut rows = Vec::new();
        for key in current
            .difference(recorded)
            .filter(|key| !given_up.contains(file_of(key)))
            .filter(|key| !moved.contains(detail_of(key)))
        {
            if let Some(entry) = sanction(sanctioned, ledger.file(), key) {
                consumed.insert(entry.ruling);
            } else {
                rows.push(key.clone());
            }
        }
        if !rows.is_empty() {
            growth.push(Growth {
                file: ledger.file().to_string(),
                rows,
            });
        }
    }
    Direction {
        growth,
        consumed: consumed.into_iter().collect(),
    }
}

/// WHEN a recorded row carries a line number, THEN its key SHALL be the row
/// with the first `:<digits>:` segment removed.
///
/// The line is not part of what a row claims: code inserted above the site
/// moves the line without moving the item, the member or the defect.
pub fn ledger_key(row: &str) -> String {
    let Some((file, rest)) = row.split_once(':') else {
        return row.to_string();
    };
    let Some((line, tail)) = rest.split_once(':') else {
        return row.to_string();
    };
    if line.is_empty() || !line.chars().all(|character| character.is_ascii_digit()) {
        return row.to_string();
    }
    format!("{file}:{tail}")
}

// endregion: --- Functions

// region:    --- Ledger: Constructors

impl Ledger {
    /// The ledger file at `file` and the rows it records.
    pub fn new(file: impl Into<String>, rows: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            file: file.into(),
            rows: rows.into_iter().map(Into::into).collect(),
        }
    }
}

// endregion: --- Ledger: Constructors

// region:    --- Ledger: Accessors

impl Ledger {
    /// The repository path of the file that records the rows.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// Every row the file records.
    pub fn rows(&self) -> &[String] {
        &self.rows
    }
}

// endregion: --- Ledger: Accessors

// region:    --- Growth: Accessors

impl Growth {
    /// The repository path of the ledger file that grew.
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The keys the branch point did not record.
    pub fn rows(&self) -> &[String] {
        &self.rows
    }
}

// endregion: --- Growth: Accessors

// region:    --- Direction: Accessors

impl Direction {
    /// The growth no exemption consumed.
    pub fn growth(&self) -> &[Growth] {
        &self.growth
    }

    /// The ruling of each record entry that admitted an added row.
    pub fn consumed(&self) -> &[&'static str] {
        &self.consumed
    }
}

// endregion: --- Direction: Accessors

// region:    --- LedgerProbe: Accessors

impl LedgerProbe {
    /// WHY the driver cannot compare a ledger in this checkout, or `None` when
    /// it can.
    pub fn skip_reason(&self) -> Option<&'static str> {
        if !self.git {
            return Some(NO_GIT);
        }
        if self.shallow {
            return Some(SHALLOW_CHECKOUT);
        }
        if !self.main {
            return Some(NO_MAIN);
        }
        None
    }
}

// endregion: --- LedgerProbe: Accessors

// region:    --- Support

/// Why git cannot be read.
const NO_GIT: &str = "git is unavailable, so the branch point cannot be read";

/// Why the branch point is not reachable.
const SHALLOW_CHECKOUT: &str = "the checkout is shallow, so the branch point is not in the history";

/// Why there is nothing to compare against.
const NO_MAIN: &str = "no `main` ref exists, so there is no branch point to compare against";

/// The keys `rows` compares by.
fn keys(rows: &[String]) -> BTreeSet<String> {
    rows.iter().map(|row| ledger_key(row)).collect()
}

/// The source files `keys` name.
fn files<'a>(keys: impl Iterator<Item = &'a String>) -> BTreeSet<&'a str> {
    keys.map(|key| file_of(key)).collect()
}

/// The details `keys` name.
fn details<'a>(keys: impl Iterator<Item = &'a String>) -> BTreeSet<&'a str> {
    keys.map(|key| detail_of(key)).collect()
}

/// The record entry that admits `key` in `file`, when the record holds one.
///
/// The entry must name the ledger file and the full key: a key the record holds
/// is admitted in its own ledger file and nowhere else.
fn sanction<'a>(
    sanctioned: &'a [SanctionedGrowth],
    file: &str,
    key: &str,
) -> Option<&'a SanctionedGrowth> {
    sanctioned
        .iter()
        .find(|entry| entry.file == file && entry.keys.contains(&key))
}

/// The source file a key names: what precedes its first colon.
fn file_of(key: &str) -> &str {
    key.split_once(':').map_or(key, |(file, _)| file)
}

/// The detail a key names: what follows its first colon. A row that keeps its
/// item and its claim but changes source file names the same detail.
fn detail_of(key: &str) -> &str {
    key.split_once(':').map_or(key, |(_, detail)| detail)
}

// endregion: --- Support
