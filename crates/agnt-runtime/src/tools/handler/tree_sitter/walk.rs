//! The directory walk the five row modes share.
//!
//! A directory answer selects files by extension through the language map,
//! parses each with the named grammar, and hands its rows to the mode's own
//! collector. The walk owns the cap, the skip tally, and the cancel poll; the
//! mode owns the row shape.

use std::path::Path;

use tree_sitter::Tree;

use super::grammar::GrammarStores;
use super::languages::language_for_extension;
use super::page::Page;

// region:    --- Types

/// What one walk keeps and finds, what it cannot read, and whether it stopped
/// early.
///
/// The same tally also drives a single-file answer: capped when the call names
/// no offset, paged when it does.
pub(super) struct WalkTally {
    /// The rows the answer carries.
    pub(super) kept: usize,
    /// Every row the parsed files carried, kept or not.
    pub(super) total: usize,
    /// The files that parsed.
    pub(super) files: usize,
    /// The files skipped because they did not read, decode, or parse.
    pub(super) unreadable: usize,
    /// Whether the cap or a cancel stopped the walk before its last file.
    pub(super) truncated: bool,
    /// The page size: the cap in the legacy regime, the page's size otherwise.
    limit: usize,
    /// The page a single-file call asked for; `None` in the legacy regime.
    page: Option<Page>,
}

impl WalkTally {
    /// A tally that keeps the first `limit` rows: the legacy cap regime and the
    /// directory walk.
    pub(super) fn capped(limit: usize) -> Self {
        Self {
            kept: 0,
            total: 0,
            files: 0,
            unreadable: 0,
            truncated: false,
            limit,
            page: None,
        }
    }

    /// A tally that keeps the rows of one page.
    pub(super) fn paged(page: Page) -> Self {
        Self {
            limit: page.limit,
            page: Some(page),
            ..Self::capped(page.limit)
        }
    }

    /// Counts one found row and says whether the answer keeps it.
    pub(super) fn found(&mut self) -> bool {
        let index = self.total;
        self.total += 1;
        match &self.page {
            Some(page) => page.holds(index),
            None => {
                if self.kept >= self.limit {
                    return false;
                }
                self.kept += 1;
                true
            }
        }
    }

    /// Whether the sequence continues past this answer: the cap stopped a
    /// legacy answer, or the page ends before the total.
    pub(super) fn truncation(&self) -> bool {
        match &self.page {
            Some(page) => page.truncated(self.total),
            None => self.total > self.kept,
        }
    }

    /// Whether the walk already collected every row it may keep.
    pub(super) fn full(&self) -> bool {
        self.kept >= self.limit
    }
}

/// Whether the walk reached its last entry or a cancel stopped it.
///
/// The cap ends the walk with a truncated answer; a cancel ends the call with the
/// kernel's cancelled error, so the caller tells the two apart.
pub(super) enum WalkOutcome {
    /// The walk ran out of entries, or the cap ended it: the answer is returned.
    Finished,
    /// The cancel probe said stop: the call answers `Cancelled`.
    Cancelled,
}

/// One parsed file a row mode reads: its path relative to the walk root (`None`
/// in a single-file answer), its source text, and its parsed tree.
pub(super) struct SourceFile<'a> {
    pub(super) file: Option<&'a str>,
    pub(super) text: &'a str,
    pub(super) tree: &'a Tree,
}

// endregion: --- Types

// region:    --- Functions

/// Walk `root` and hand every file whose extension maps to `language` to
/// `collect`.
///
/// A file that does not read, decode, or parse counts in `unreadable` and the
/// walk moves on. `stop` is polled before each file: when it says stop the walk
/// ends, records the stop in `truncated`, and answers `Cancelled`; when the cap
/// is already met the walk ends with a truncated answer.
pub(super) fn walk_language_files<F, S>(
    stores: &GrammarStores,
    root: &Path,
    language: &str,
    tally: &mut WalkTally,
    stop: &mut S,
    mut collect: F,
) -> WalkOutcome
where
    F: FnMut(&str, &str, &Tree, &mut WalkTally),
    S: FnMut() -> bool,
{
    use ignore::WalkBuilder;

    let mut walk = WalkBuilder::new(root);
    walk.standard_filters(true);
    // An ignore file applies outside a git repository too.
    walk.require_git(false);

    for entry in walk.build() {
        if stop() {
            tally.truncated = true;
            return WalkOutcome::Cancelled;
        }
        if tally.full() {
            tally.truncated = true;
            return WalkOutcome::Finished;
        }
        let Ok(entry) = entry else { continue };
        if entry.file_type().is_some_and(|ft| ft.is_dir()) {
            continue;
        }
        let path = entry.path();
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default();
        if language_for_extension(extension) != Some(language) {
            continue;
        }
        let Ok((source, tree)) = stores.get_or_parse(path, language) else {
            tally.unreadable += 1;
            continue;
        };
        let relative = path.strip_prefix(root).unwrap_or(path);
        tally.files += 1;
        collect(&relative.to_string_lossy(), source.as_str(), &tree, tally);
    }
    // A cap crossed inside the last file drops rows without ever reaching the
    // stop-at-the-top check, so the tally reports the truncation itself.
    if tally.total > tally.kept {
        tally.truncated = true;
    }
    WalkOutcome::Finished
}

// endregion: --- Functions
