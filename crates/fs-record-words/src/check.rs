//! The field checks of a write against the description of a kind, public so a host that composes records (owned parts) asks them
//! instead of writing them again.
//!
//! Pattern: Parse, don't validate - texts in, canonical values out ([`checked_fields`]); a state asked whole ([`require_complete`]).
//! Deviation: none. The words use these two functions themselves, so a host and the words can never differ.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};

use crate::{Fields, ResolvedKind};

/// The one field the store makes itself on a create: the `id` every kind inherits from the base object (the unit gives the id).
/// A fact of the object standard, not a choice of a kind. Any other required read-only field is written only by natives and stays
/// required through the generic words (it is never exempt, so a create cannot leave the kind's invariant empty).
const MADE_BY_THE_STORE: &str = "id";

fn bad(detail: &str) -> Refusal {
    Refusal::saying(&kinds::BAD_ARGUMENTS, detail)
}

/// When a read-only field refuses a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadOnly {
    /// Always: the shared words never write a read-only field (natives do).
    Refused,
    /// Only when the record is stored already; a new record may set it once (an owned part is made with its fields).
    /// `OnceStored` is only for the owned parts a host composes, never for the parent of a generic create (K1).
    OnceStored,
}

/// The checked values `asked` (texts by field name) for a write on `kind`, canonical, by field name.
///
/// Refuses (`bad-arguments`) a name the description lacks, a read-only field as `lock` says (the id the store makes is refused under
/// every lock: a caller never picks it), two values for a one-value field and a
/// value the field's type refuses; the first refusal fails the whole call. Whether the record is stored is the caller's to say, as
/// `lock`; the required fields are asked by [`require_complete`] on the whole state.
///
/// # Errors
/// [`Refusal`] `bad-arguments` as above.
pub fn checked_fields(
    kind: &ResolvedKind,
    asked: &Fields,
    lock: ReadOnly,
) -> Result<Fields, Refusal> {
    let mut checked = Fields::new();
    for (name, texts) in asked {
        let field = kind
            .description()
            .find_field(name)
            .ok_or_else(|| bad("an unknown field"))?;
        if name == MADE_BY_THE_STORE {
            return Err(bad("a field the store makes"));
        }
        if field.read_only && lock == ReadOnly::Refused {
            return Err(bad("a read-only field"));
        }
        if texts.len() > 1 && !field.multiple {
            return Err(bad("two values for a one-value field"));
        }
        let mut values = Vec::new();
        for text in texts {
            values.push(
                field
                    .check_typed(kind.basic(), text)
                    .map_err(|_| bad("a value the field refuses"))?,
            );
        }
        checked.insert(name.clone(), values);
    }
    Ok(checked)
}

/// The whole state `all` of a record of `kind` holds every required field; the record id the store makes does not count as missing.
///
/// # Errors
/// [`Refusal`] `bad-arguments` ("a required field is missing") for the first required field that is empty.
pub fn require_complete(kind: &ResolvedKind, all: &Fields) -> Result<(), Refusal> {
    for field in &kind.description().fields {
        let has = all
            .get(&field.name)
            .is_some_and(|v| v.iter().any(|t| !t.is_empty()));
        let made = field.read_only && field.name == MADE_BY_THE_STORE;
        if field.required && !made && !has {
            return Err(bad("a required field is missing"));
        }
    }
    Ok(())
}
