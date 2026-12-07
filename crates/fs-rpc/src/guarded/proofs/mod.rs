//! The proofs of sight of a guarded module (OE-3): the table that issues and redeems, the door around it, the links.
//! Contract and rules: `fs_interfaces::object::proof`.
//!
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.
//!
//! LINKED ONLY. Until the wire has `prove` and `redeem` (OE-2) no proof is issued or redeemed over a socket: the
//! `FormSource` server of a connection does not even hold the table.

mod door;
#[cfg(test)]
mod kit_tests;
mod links;
mod receive;
mod table;

pub(super) use door::Proofs;
pub use links::{Linked, Redeemer};
pub use receive::shown;
