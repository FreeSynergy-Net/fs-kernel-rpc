//! What a kind IS, where that decides which shared words it can never have.
//!
//! Pattern: Value Object - a closed set of natures, each one of a kind with an own door. The absence of the five shared second-wave
//! words is DERIVED from the nature (see [`crate::ResolvedKind::joins`]), so a sheet that forgets to strike them still has them
//! absent; a sheet can only ADD natures (tighten), never remove one.

/// A nature of a kind that has an own door: a copy, a link or an archive of such a record would walk around that door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Nature {
    /// The kind of the anchor record (person): the anchor is one and never copied, linked or archived by a shared word.
    Anchor,
    /// An account kind (a login): its door is the account module.
    Account,
    /// A vault entry: its door is the vault.
    Vault,
    /// A kind whose RECORD ITSELF is a secret (the vault case), added by the host as one more tighten-only mark. A kind that only
    /// has secret FIELDS is not this: it keeps the five words, and a clone leaves those fields empty (derived, see
    /// [`crate::ResolvedKind::secret_fields`]).
    SecretRecord,
}

/// What the providing module IS, taken from the module's own identity (never from a sheet line): the nature of its kinds follows,
/// so a sheet that says nothing still has the five words absent on the anchor, account and vault kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Provider {
    /// An ordinary records module: no nature of its own.
    #[default]
    Records,
    /// The module that holds the anchor record of the store (person).
    AnchorHolder,
    /// The account module.
    Accounts,
    /// The vault.
    Vault,
}

impl Provider {
    /// The nature its kinds have (`None` for an ordinary module).
    #[must_use]
    pub fn nature(self) -> Option<Nature> {
        match self {
            Self::Records => None,
            Self::AnchorHolder => Some(Nature::Anchor),
            Self::Accounts => Some(Nature::Account),
            Self::Vault => Some(Nature::Vault),
        }
    }
}
