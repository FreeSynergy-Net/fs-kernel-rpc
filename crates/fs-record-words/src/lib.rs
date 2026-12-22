//! The shared write words of every record kind, once.
//!
//! Pattern: Strategy - one object per write word of the function sets (`create`, `update`, `delete`, `restore`, `purge`, and `clone`, `link`, `unlink`, `archive`, `unarchive`), found by
//! its key and written once for every kind; a kind is DATA ([`ResolvedKind`]), the store is a PORT ([`RecordUnit`]). Deviation: the
//! trait carries the unit as a TYPE PARAMETER (`RecordWord<U>`), so `dyn RecordWord<HostUnit>` stays object-safe.
//!
//! What a word does, in this order, always in ONE unit: refuse an argument that fakes a fact (`about.`), read the stored record,
//! check the edit against the description, build the facts of the two states (stored, proposed) and of the sender itself, ask the
//! rules of the kind, then write one batch with the revision the facts were read from. A rule that does not answer `Yes` refuses
//! (fail closed) and carries the name of its text object. Rights are not here: the door asked them before.

mod anchor;
mod ask;
mod basic;
mod bus;
mod check;
mod clone_word;
mod copy;
mod edit;
mod flow;
mod kind;
mod link_word;
mod nature;
mod problem;
mod state_word;
mod unit;
mod word;
mod word_key;
mod words;

#[cfg(any(test, feature = "fake"))]
mod memory;

pub use self::check::{ReadOnly, checked_fields, require_complete};
pub use self::copy::{CopyOf, Derived, PartCopy, Source, Target};
pub use self::kind::{ResolvedKind, Rule};
pub use self::nature::{Nature, Provider};
pub use self::problem::KindProblem;
pub use self::unit::{Fields, RecordUnit, Stored, Write, WriteKind};
pub use self::word::RecordWord;
pub use self::words::record_words;

#[cfg(any(test, feature = "fake"))]
pub use self::memory::MemoryUnit;
