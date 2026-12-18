//! The section walk every picker table shares.
//!
//! A picker's options carry their section as data, and the walk derives one head
//! row per contiguous run of the same key from the FILTERED options. Heads are
//! never stored as items, so a section whose options a query filtered out loses its
//! head with them.
//!
//! The walk is the one place the head placement is decided: both surfaces map the
//! rows it reports into their own row type, so neither can drift on where a head
//! sits or on which index the selection covers.

// region:    --- Types

/// One row of a sectioned table: a head, or a row of the caller's own data.
#[derive(Debug, Clone, PartialEq)]
pub enum SectionRow<T> {
    /// The head of a section: it groups the rows under it and takes no selection.
    Head(String),
    /// A row the selection can cover.
    Row(T),
}

/// A table's rows with their derived heads, and where the selection landed.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionedRows<T> {
    /// The rows, in the options' order.
    pub rows: Vec<SectionRow<T>>,
    /// The row of the selected option. `None` when there is no option at all.
    pub selected: Option<usize>,
    /// The first data row's index. `None` when there is no option at all.
    pub first_row: Option<usize>,
}

// endregion: --- Types

// region:    --- Functions

/// Walk `options` and build the table rows: a head at every section transition,
/// then the row the caller makes of the option. `section_of` is the key a row is
/// grouped by — `None` for a row that belongs to no section, which never opens one —
/// `head_of` labels the option that opens a section, so a caller can derive the label
/// from the clock (the session days read Today and Yesterday off it), and `row_of`
/// maps an option to the caller's own row type.
///
/// The reported indices count the heads the walk inserted, so a selection on the
/// second option lands on the second data row and never on a head.
pub fn sectioned<'a, O, K, T>(
    options: &'a [O],
    selection: usize,
    section_of: impl Fn(&'a O) -> Option<K>,
    head_of: impl Fn(&O) -> String,
    row_of: impl Fn(&'a O) -> T,
) -> SectionedRows<T>
where
    K: PartialEq,
{
    let mut rows = Vec::with_capacity(options.len() + 2);
    let mut current: Option<K> = None;
    let mut selected = None;
    let mut first_row = None;
    for (index, option) in options.iter().enumerate() {
        let section = section_of(option);
        if opens_section(current.as_ref(), section.as_ref()) {
            rows.push(SectionRow::Head(head_of(option)));
        }
        current = section;
        first_row.get_or_insert(rows.len());
        rows.push(SectionRow::Row(row_of(option)));
        if index == selection {
            selected = Some(rows.len() - 1);
        }
    }
    SectionedRows {
        rows,
        selected,
        first_row,
    }
}

/// How many heads the walk emits for `options`: one per contiguous run of the same
/// section key. A caller that needs the count before it paints (the session
/// picker's overflow cue) reads it here, so the count and the painted heads cannot
/// disagree.
pub fn section_head_count<'a, O, K>(
    options: &'a [O],
    section_of: impl Fn(&'a O) -> Option<K>,
) -> usize
where
    K: PartialEq,
{
    let mut heads = 0;
    let mut current: Option<K> = None;
    for option in options {
        let section = section_of(option);
        if opens_section(current.as_ref(), section.as_ref()) {
            heads += 1;
        }
        current = section;
    }
    heads
}

impl<T> SectionedRows<T> {
    /// The selected row, falling back to the first data row: the index a table
    /// highlights when its selection outran the options.
    pub fn selected_or_first(&self) -> Option<usize> {
        self.selected.or(self.first_row)
    }
}

// endregion: --- Functions

// region:    --- Support

/// Whether `next` opens a new section after `previous`: entering any section does,
/// and a row that belongs to none (`None`) never does.
fn opens_section<K: PartialEq>(previous: Option<&K>, next: Option<&K>) -> bool {
    next.is_some() && previous != next
}

// endregion: --- Support
