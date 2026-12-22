//! Who may read what a door publishes: the list the PUBLISHER keeps.
//!
//! Pattern: Value Object (a checked set of provider names) used as an Allow List - the publisher names its readers, the
//! composition root asks it ([`allows`](ReaderList::allows)) before it hands out a read link. Deviation: none. The list is
//! DATA of the publisher (its maker reads it from the module's own settings); the default is nobody.

use std::collections::BTreeSet;

use fs_kernel_types::{CheckedName, ProviderName, TypeProblem};

/// Pattern: Allow List - the modules a publisher lets read its published kinds. Empty = nobody (fails closed); a holder
/// that is not listed gets no read link, whatever it declared it reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReaderList(BTreeSet<ProviderName>);

impl ReaderList {
    /// Nobody may read.
    pub const NONE: Self = Self(BTreeSet::new());

    /// Exactly these modules may read.
    pub fn of(readers: impl IntoIterator<Item = ProviderName>) -> Self {
        Self(readers.into_iter().collect())
    }

    /// The list from the names a maker found in its data (parse, don't validate): one bad name refuses the whole list, so a
    /// typo never turns into a wider or a silently smaller list.
    ///
    /// # Errors
    /// The problem of the first name that is no provider name.
    pub fn parse<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<Self, TypeProblem> {
        names
            .into_iter()
            .map(ProviderName::parse)
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Whether `holder` is listed.
    #[must_use]
    pub fn allows(&self, holder: &ProviderName) -> bool {
        self.0.contains(holder)
    }

    /// Whether nobody is listed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The listed modules, in order.
    pub fn iter(&self) -> impl Iterator<Item = &ProviderName> {
        self.0.iter()
    }
}
