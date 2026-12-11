//! The page a row-mode call asks for: a 0-based skip and a page size.

// region:    --- Types

/// One page of a result sequence: the 0-based skip and the page size.
#[derive(Debug, Clone, Copy)]
pub(super) struct Page {
    pub(super) offset: usize,
    pub(super) limit: usize,
}

impl Page {
    /// Whether the result at this 0-based index belongs to the page.
    pub(super) fn holds(&self, index: usize) -> bool {
        index >= self.offset && index < self.offset.saturating_add(self.limit)
    }

    /// The 1-based display position of the page's last result. A zero page size
    /// leaves it at `offset`; an offset at or past the end leaves it at `total`.
    fn last(&self, total: usize) -> usize {
        self.offset.saturating_add(self.limit).min(total)
    }

    /// Whether the sequence continues past this page.
    pub(super) fn truncated(&self, total: usize) -> bool {
        self.last(total) < total
    }

    /// The 1-based inclusive range the page covers, or `None` when it is empty.
    pub(super) fn range(&self, total: usize) -> Option<(usize, usize)> {
        let last = self.last(total);
        (last > self.offset).then(|| (self.offset + 1, last))
    }
}

// endregion: --- Types
