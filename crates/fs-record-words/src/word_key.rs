//! The key of a word, once, and the word it stands on.
//!
//! Pattern: Value Object (with Chain of Responsibility as data) - every word has ONE key constant; a word that stands on another
//! (`clone` on `create`, `link`, `unlink` and `archive` on `update`, `unarchive` on `archive`) names it here, so a kind that tightens
//! the base word's rules tightens the derived word too (tighten-only, never loosened). No branch on a word name anywhere.

/// The key of one word and the word its rules are asked after (`None`: it stands alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WordKey {
    key: &'static str,
    base: Option<&'static WordKey>,
}

impl WordKey {
    const fn alone(key: &'static str) -> Self {
        Self { key, base: None }
    }

    const fn on(key: &'static str, base: &'static WordKey) -> Self {
        Self {
            key,
            base: Some(base),
        }
    }

    pub(crate) const fn name(&self) -> &'static str {
        self.key
    }

    /// The keys whose rules are asked for this word, the base first (a chain), then its own.
    pub(crate) fn chain(&self) -> Vec<&'static str> {
        let mut keys = self.base.map(WordKey::chain).unwrap_or_default();
        keys.push(self.key);
        keys
    }
}

pub(crate) const CREATE: WordKey = WordKey::alone("create");
pub(crate) const UPDATE: WordKey = WordKey::alone("update");
pub(crate) const DELETE: WordKey = WordKey::alone("delete");
pub(crate) const RESTORE: WordKey = WordKey::alone("restore");
pub(crate) const PURGE: WordKey = WordKey::alone("purge");
pub(crate) const CLONE: WordKey = WordKey::on("clone", &CREATE);
pub(crate) const LINK: WordKey = WordKey::on("link", &UPDATE);
pub(crate) const UNLINK: WordKey = WordKey::on("unlink", &UPDATE);
pub(crate) const ARCHIVE: WordKey = WordKey::on("archive", &UPDATE);
pub(crate) const UNARCHIVE: WordKey = WordKey::on("unarchive", &ARCHIVE);

/// The five shared words of the second wave: a kind with an own door never joins them.
pub(crate) const SECOND_WAVE: [WordKey; 5] = [CLONE, LINK, UNLINK, ARCHIVE, UNARCHIVE];
