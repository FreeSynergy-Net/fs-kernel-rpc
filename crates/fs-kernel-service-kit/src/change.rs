//! What changed, as the values of the module contract (`fs_kernel_interfaces::module`).
//!
//! Pattern: Adapter (log entry -> `ChangeRef`, outcome -> `Applied`, clash -> conflict); no behaviour of its own.

use fs_kernel_interfaces::module::{
    Applied, ChangeKind, ChangeRef, Conflict, FieldClash, Origin, Refusal,
};
use fs_kernel_types::{BasicValue as _, Utc};
use fs_objects::Activity;

/// What a `ChangeRef` says about the record, and for an undo the head of the unit it takes back. The module fills it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    /// The record id the change is about.
    pub object: String,
    /// The activity that was taken back (the UUID as a number).
    pub undoes: Option<u128>,
}

fn kind_of(a: &Activity) -> ChangeKind {
    match a.kind.as_str() {
        "Create" => ChangeKind::Create,
        "Delete" => ChangeKind::Delete,
        "Undo" => ChangeKind::Undo,
        _ => ChangeKind::Update,
    }
}

/// A head activity as the `ChangeRef`: the record it is about (`seen`), the revisions, who and from where, what and when.
#[must_use]
pub fn change_ref(a: &Activity, seen: &Seen) -> ChangeRef {
    let before = if a.kind.as_str() == "Create" {
        String::new()
    } else {
        a.revision.saturating_sub(1).to_string()
    };
    let person = a
        .owner
        .as_ref()
        .map_or_else(|| a.actor.clone(), |p| p.id.canonical());
    let origin = Origin::new(
        &person,
        a.origin.program().unwrap_or(""),
        a.origin.instance().unwrap_or(""),
        a.origin.device().unwrap_or(""),
    );
    let at = Utc::from_millis(a.at.timestamp_millis());
    let change = ChangeRef::new(
        &a.id.as_uuid().to_string(),
        &seen.object,
        &a.revision.to_string(),
        &before,
        origin,
        kind_of(a),
        at,
    );
    match seen.undoes {
        Some(bits) => change.undoing(&uuid::Uuid::from_u128(bits).to_string()),
        None => change,
    }
}

/// What a command made, as `Applied`: the record it points at, the short code for people and the head activity, if one was written.
#[must_use]
pub fn applied(record: &str, text: &str, head: Option<&Activity>, seen: &Seen) -> Applied {
    let mut a = Applied::default();
    record.clone_into(&mut a.record);
    text.clone_into(&mut a.text);
    a.change = head.map(|head| change_ref(head, seen));
    a
}

/// The conflict of an `expect` or an undo: 409 with the last change and the paths that changed since.
#[must_use]
pub fn clash(by: &Activity, seen: &Seen, paths: &[String]) -> Refusal {
    let fields = paths
        .iter()
        .map(|p| FieldClash::new(p, "", "").on(&seen.object))
        .collect();
    Refusal::conflict(
        "the record was changed since it was read",
        Conflict::new(change_ref(by, seen), fields),
    )
}

#[cfg(test)]
#[path = "change_tests.rs"]
mod tests;
