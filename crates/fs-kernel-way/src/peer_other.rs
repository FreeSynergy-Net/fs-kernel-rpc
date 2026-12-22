//! The caller this process is, where the system says no user (wasm32): there is none, so nobody is the owner (fail closed).
//!
//! Pattern: Null Object - the answer of a system with no users.

use crate::Caller;

/// The caller this process is: none on a system without users.
#[must_use]
pub fn own_caller() -> Option<Caller> {
    None
}
