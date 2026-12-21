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
    /// A kind whose fields hold secrets that live in the record itself (not a clearable pin): its door keeps them.
    Secret,
}
