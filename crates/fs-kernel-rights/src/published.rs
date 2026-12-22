//! Reads of published kinds pass; everything else is asked of the rules behind.
//!
//! Pattern: Specification + Strategy by kind - [`PublishedRead`] answers ONE question itself (a read of a record whose kind
//! is published) and hands every other one to the rules it wraps. Deviation: the contract's `Ask` carries no kind, so the
//! module says it per record ([`RecordKinds`]). It is a `Decide` of the decision standard.
//! Extends: `fs_kernel_interfaces::module::RightsRules`

use std::collections::BTreeSet;

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Allowed, Ask, Caller, Context, Denied, HiddenReason, READ_COMMAND, RightsRules, Verdict,
};
use fs_kernel_types::KindName;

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
///
/// PRECONDITION (SECURITY): a record id names ONE record across all kinds of the module. The contract's `Ask` carries no
/// kind, so the id alone decides: were a record of a kind that is not published to share the id of a published one, it
/// would be read WHOLE by anyone on a living connection. A module that cannot say for sure answers `None` (not shown).
/// Every module that publishes runs [`check_record_kinds`] over its records.
pub trait RecordKinds: Send + Sync {
    /// The kind of `record`; `None` for one the module does not keep, or for an id it cannot tie to one kind. It is told
    /// nothing about the asker.
    fn kind_of(&self, record: &str) -> Option<KindName>;
}

/// Pattern: Value Object - one record a module keeps, as the kit [`check_record_kinds`] is told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptRecord {
    id: String,
    kind: KindName,
}

impl KeptRecord {
    /// The record `id` the module keeps as a `kind`.
    #[must_use]
    pub fn new(id: &str, kind: KindName) -> Self {
        Self {
            id: id.to_owned(),
            kind,
        }
    }
}

/// Pattern: Value Object - the first kit row a module broke.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum KindsBroken {
    /// RK1: one id is kept as two kinds.
    TwoKinds(KeptRecord),
    /// RK2: [`RecordKinds::kind_of`] says another kind than the one the record is kept as (saying none is allowed:
    /// that record is then not shown).
    OtherKind(KeptRecord),
}

/// The conformance kit of [`RecordKinds`]: `kept` are all records of the module (its samples in a test).
///
/// # Errors
/// The first broken row.
pub fn check_record_kinds(
    records: &dyn RecordKinds,
    kept: &[KeptRecord],
) -> Result<(), KindsBroken> {
    let mut seen = std::collections::BTreeMap::new();
    for one in kept {
        if seen
            .insert(&one.id, &one.kind)
            .is_some_and(|k| *k != one.kind)
        {
            return Err(KindsBroken::TwoKinds(one.clone()));
        }
    }
    for one in kept {
        if records.kind_of(&one.id).is_some_and(|k| k != one.kind) {
            return Err(KindsBroken::OtherKind(one.clone()));
        }
    }
    Ok(())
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

impl<'a, K: RecordKinds, R: RightsRules> Decide<Ask<'a>> for PublishedRead<K, R> {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        let read = ask.command == READ_COMMAND
            && ask.record.is_some_and(|record| self.open(ask.who, record));
        if read {
            Ruling::Yes(Allowed::new())
        } else {
            self.rest.decide(ask)
        }
    }
}

impl<K: RecordKinds, R: RightsRules> RightsRules for PublishedRead<K, R> {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        if self.open(who, record) {
            None
        } else {
            self.rest.hidden(who, record, field)
        }
    }
}
