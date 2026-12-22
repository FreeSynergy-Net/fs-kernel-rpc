//! The facts "this reference field points at the anchor": built from what the unit told, never guessed.
//!
//! Pattern: Tell, don't ask - the unit says which record is the anchor (`Stored::anchor_id`, a checked `Reference`; values
//! compare typed, parsed with the same rules); this builds one fact per reference field. A field that is not a reference, has
//! no value or a value that does not parse, or a store whose anchor is unknown, gets NO fact, so the leaf
//! `record.is-anchor(field=..)` answers `Open` and the rule fails closed. `no` is said only when both sides are known.

use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::object::anchor_ref_fact;
use fs_kernel_types::{BasicType, BasicValue, Reference};

use crate::{ResolvedKind, Stored};

/// The facts `about.stored.ref.<field>.anchor` of the stored record (`yes` when any value of the field is the anchor).
pub(crate) fn facts(kind: &ResolvedKind, stored: &Stored) -> Vec<Value> {
    let Some(anchor) = stored.anchor_id.as_ref() else {
        return Vec::new();
    };
    kind.description()
        .fields
        .iter()
        .filter(|field| field.basic == BasicType::Reference)
        .filter_map(|field| {
            let values = stored.fields.get(&field.name)?;
            // typed values: a value that does not parse (empty, not absolute) says nothing, so the field gets no fact
            let parsed = values
                .iter()
                .map(|v| Reference::parse(v))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            if parsed.is_empty() {
                return None;
            }
            let points = parsed.iter().any(|v| v == anchor);
            Some(Value::new(
                &anchor_ref_fact(&field.name),
                if points { "yes" } else { "no" },
            ))
        })
        .collect()
}
