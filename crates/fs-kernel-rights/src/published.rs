//! Reads of published kinds pass; everything else is asked of the rules behind.
//!
//! Pattern: Specification + Strategy by kind - [`PublishedRead`] answers ONE question itself (a read of a record whose kind
//! is published) and hands every other one to the rules it wraps. Deviation: the contract's `Ask` carries no kind, so the
//! module says it per record ([`RecordKinds`]). Behind `RightsRules`, so the decision standard needs one adapter later.
//! Extends: `fs_interfaces::module::RightsRules`

use std::collections::BTreeSet;

use fs_interfaces::module::{
    Ask, Caller, Context, HiddenReason, READ_COMMAND, RightsRules, Verdict,
};
use fs_types::KindName;

/// Pattern: Value Object - names of kinds. Empty = none (the `Default`: fail closed).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KindSet(BTreeSet<KindName>);

impl KindSet {
    /// No kind.
    pub const NONE: Self = Self(BTreeSet::new());

    /// The set of `kinds`.
    #[must_use]
    pub fn of(kinds: impl IntoIterator<Item = KindName>) -> Self {
        Self(kinds.into_iter().collect())
    }

    /// Whether `kind` is one of the set.
    #[must_use]
    pub fn holds(&self, kind: &KindName) -> bool {
        self.0.contains(kind)
    }

    /// Whether there is no kind.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The kinds in both.
    #[must_use]
    pub fn meet(&self, other: &Self) -> Self {
        Self(self.0.intersection(&other.0).cloned().collect())
    }

    /// The kinds, in order.
    pub fn iter(&self) -> impl Iterator<Item = &KindName> {
        self.0.iter()
    }
}

/// Pattern: Strategy - the module's own knowledge of what kind a record it keeps is.
pub trait RecordKinds: Send + Sync {
    /// The kind of `record`; `None` for one the module does not keep. It is told nothing about the asker.
    fn kind_of(&self, record: &str) -> Option<KindName>;
}

/// Pattern: Specification - `form.read` of a record of a published kind, on a living connection, passes for whoever asks,
/// and none of its fields is hidden: a published kind is published whole. Every other command, every record of another or
/// of no kind, and a question without a record are the rules behind.
pub struct PublishedRead<K: RecordKinds, R: RightsRules> {
    published: KindSet,
    records: K,
    rest: R,
}

impl<K: RecordKinds, R: RightsRules> PublishedRead<K, R> {
    /// `published` kinds readable, everything else as `rest` says.
    #[must_use]
    pub fn new(published: KindSet, records: K, rest: R) -> Self {
        Self {
            published,
            records,
            rest,
        }
    }

    fn open(&self, who: &Context, record: &str) -> bool {
        matches!(who.caller(), Caller::Connection { .. })
            && who.link().living()
            && self
                .records
                .kind_of(record)
                .is_some_and(|kind| self.published.holds(&kind))
    }
}

impl<K: RecordKinds, R: RightsRules> RightsRules for PublishedRead<K, R> {
    fn may(&self, ask: &Ask<'_>) -> Verdict {
        let read = ask.command == READ_COMMAND
            && ask.record.is_some_and(|record| self.open(ask.who, record));
        if read {
            Verdict::Allow
        } else {
            self.rest.may(ask)
        }
    }

    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if self.open(who, record) {
            None
        } else {
            self.rest.hidden(who, record, field)
        }
    }
}
