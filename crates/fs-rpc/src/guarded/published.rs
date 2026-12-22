//! What a door shows a neighbour, bound by the DOOR itself - whatever the rules of the module say.
//!
//! Pattern: Specification (is this record of a published kind) held by the seat of a read link, + Null Object
//! ([`NoRecords`]: a door that was told nothing knows no kind and shows nothing). Deviation: none.

use std::collections::HashMap;
use std::rc::Rc;

use fs_kernel_interfaces::module::Page;
use fs_kernel_rights::{KindSet, RecordKinds};
use fs_kernel_types::KindName;

use super::ReaderList;

/// Pattern: Null Object - no record has a kind.
struct NoRecords;

impl RecordKinds for NoRecords {
    fn kind_of(&self, _: &str) -> Option<KindName> {
        None
    }
}

/// Pattern: Specification - the kinds and the module's knowledge of which record is which. Fails closed: a record whose
/// kind is not known is not shown.
#[derive(Clone)]
pub(super) struct Published {
    kinds: KindSet,
    records: Rc<dyn RecordKinds>,
    /// Who may read; nobody unless the maker says so.
    readers: ReaderList,
}

impl Default for Published {
    fn default() -> Self {
        Self::of(KindSet::NONE, NoRecords)
    }
}

impl Published {
    pub(super) fn of(kinds: KindSet, records: impl RecordKinds + 'static) -> Self {
        Self {
            kinds,
            records: Rc::new(records),
            readers: ReaderList::NONE,
        }
    }

    /// The same readers, other kinds: `publishes` after `readable_by` keeps the list (the order of the two calls is no rule).
    pub(super) fn publishing(self, kinds: KindSet, records: impl RecordKinds + 'static) -> Self {
        Self {
            kinds,
            records: Rc::new(records),
            readers: self.readers,
        }
    }

    pub(super) fn with_readers(mut self, readers: ReaderList) -> Self {
        self.readers = readers;
        self
    }

    pub(super) fn readers(&self) -> &ReaderList {
        &self.readers
    }

    /// The same, narrowed to what a holder `reads`.
    pub(super) fn meet(&self, reads: &KindSet) -> Self {
        Self {
            kinds: self.kinds.meet(reads),
            records: self.records.clone(),
            readers: self.readers.clone(),
        }
    }

    pub(super) fn kinds(&self) -> &KindSet {
        &self.kinds
    }

    /// Whether `record` is of one of the kinds.
    pub(super) fn shows(&self, record: &str) -> bool {
        self.records
            .kind_of(record)
            .is_some_and(|kind| self.kinds.holds(&kind))
    }

    /// Cut a page of the module down to what a neighbour gets: records of the kinds, no command (the link only reads),
    /// no count. An id the module gave twice names no ONE record: the door cannot know its kind, so both go.
    pub(super) fn cut(&self, page: &mut Page) {
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for record in &page.records {
            *seen.entry(&record.id).or_default() += 1;
        }
        let twice: Vec<String> = seen
            .into_iter()
            .filter(|(_, n)| *n > 1)
            .map(|(id, _)| id.to_owned())
            .collect();
        page.records
            .retain(|r| !twice.contains(&r.id) && self.shows(&r.id));
        page.may.clear();
        for record in &mut page.records {
            record.may.clear();
        }
        page.total = None;
        page.estimate = None;
    }
}
