//! The arguments of a write, checked against the description of the kind.
//!
//! Pattern: Parse, don't validate - texts in, canonical values out; an argument that names no field, a read-only field, two values
//! for a one-value field or a value the field refuses fails the whole command. The text of the caller is not repeated.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::Stamped;

use crate::{Fields, ReadOnly, ResolvedKind, checked_fields, require_complete};

/// The checked values the command carries, by field name.
pub(crate) fn changes(kind: &ResolvedKind, sent: &Stamped) -> Result<Fields, Refusal> {
    let mut asked = Fields::new();
    for argument in &sent.command().what.args {
        asked
            .entry(argument.path.clone())
            .or_default()
            .push(argument.text.clone());
    }
    checked_fields(kind, &asked, ReadOnly::Refused)
}

/// `old` with `changes` laid over it; refused when a required field is then empty. The record id the store makes does not count as
/// missing.
pub(crate) fn merged(
    kind: &ResolvedKind,
    old: &Fields,
    changes: &Fields,
) -> Result<Fields, Refusal> {
    let mut all = old.clone();
    all.extend(changes.iter().map(|(k, v)| (k.clone(), v.clone())));
    require_complete(kind, &all)?;
    Ok(all)
}
