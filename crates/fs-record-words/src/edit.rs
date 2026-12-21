//! The arguments of a write, checked against the description of the kind.
//!
//! Pattern: Parse, don't validate - texts in, canonical values out; an argument that names no field, a read-only field, two values
//! for a one-value field or a value the field refuses fails the whole command. The text of the caller is not repeated.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_interfaces::object::Stamped;

use crate::flow::bad;
use crate::{Fields, ResolvedKind};

/// The checked values the command carries, by field name.
pub(crate) fn changes(kind: &ResolvedKind, sent: &Stamped) -> Result<Fields, Refusal> {
    let mut asked = Fields::new();
    for argument in &sent.command().what.args {
        asked
            .entry(argument.path.clone())
            .or_default()
            .push(argument.text.clone());
    }
    let mut checked = Fields::new();
    for (name, texts) in asked {
        let field = kind
            .description()
            .find_field(&name)
            .ok_or_else(|| bad("an unknown field"))?;
        if field.read_only {
            return Err(bad("a read-only field"));
        }
        if texts.len() > 1 && !field.multiple {
            return Err(bad("two values for a one-value field"));
        }
        let mut values = Vec::new();
        for text in &texts {
            values.push(
                field
                    .check_typed(kind.basic(), text)
                    .map_err(|_| bad("a value the field refuses"))?,
            );
        }
        checked.insert(name, values);
    }
    Ok(checked)
}

/// The one field the store makes itself on a create: the `id` every kind inherits from the base object (the unit gives the id).
/// A fact of the object standard, not a choice of a kind. Any other required read-only field is written only by natives and stays
/// required through the generic words (it is never exempt, so a create cannot leave the kind's invariant empty).
const MADE_BY_THE_STORE: &str = "id";

/// `old` with `changes` laid over it; refused when a required field is then empty. The record id the store makes does not count as
/// missing.
pub(crate) fn merged(
    kind: &ResolvedKind,
    old: &Fields,
    changes: &Fields,
) -> Result<Fields, Refusal> {
    let mut all = old.clone();
    all.extend(changes.iter().map(|(k, v)| (k.clone(), v.clone())));
    for field in &kind.description().fields {
        let has = all
            .get(&field.name)
            .is_some_and(|v| v.iter().any(|t| !t.is_empty()));
        let made = field.read_only && field.name == MADE_BY_THE_STORE;
        if field.required && !made && !has {
            return Err(bad("a required field is missing"));
        }
    }
    Ok(all)
}
