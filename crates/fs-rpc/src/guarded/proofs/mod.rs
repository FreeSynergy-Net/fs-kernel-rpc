//! The proofs of sight of a guarded module (OE-3, OE-4b): the table that issues and redeems, the door around it, the
//! links, and the `sees` step of a write in which the DOOR redeems. A module never gets a proof and never redeems one.
//! Contract and rules: `fs_kernel_interfaces::object::proof`.
//!
//! Pattern: Facade (declarations); the pattern of the parts stands in their own files.
//!
//! LINKED ONLY. Until the wire has `prove` and `redeem` (OE-2) no proof is issued or redeemed over a socket: the
//! `FormSource` server of a connection does not even hold the table, and a command over it brings no proof.

mod door;
#[cfg(test)]
mod kit_tests;
mod links;
mod receive;
mod sees;
mod table;

pub(super) use door::{Proofs, RecordForms};
pub use links::{Linked, Redeemer};
pub(super) use sees::Beside;
