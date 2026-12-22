//! What the notes say and keep about taking a change back.
//!
//! Pattern: Test Spy - the test sets what `command_of` answers and counts how often the door came.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};

use fs_kernel_interfaces::module::{ChangeKind, ChangeRef, Conflict, FieldClash, Origin, Refusal};
use fs_kernel_types::Utc;

pub struct Undo {
    /// What `command_of` answers.
    pub made_by: RefCell<Option<String>>,
    /// The lookup itself fails, with a conflict on the secret of the first note.
    pub lookup_fails: Cell<bool>,
    /// How often `command_of` ran.
    pub asked: Cell<u32>,
    /// How often `revert` ran.
    pub reverted: Cell<u32>,
}

impl Default for Undo {
    fn default() -> Self {
        Self {
            made_by: RefCell::new(Some(super::SET.to_owned())),
            lookup_fails: Cell::default(),
            asked: Cell::default(),
            reverted: Cell::default(),
        }
    }
}

/// A conflict that names the secret of the first note (what the door must screen); `record` is its name for the clash.
pub fn secret_conflict(change: &str, secret: &str, record: &str) -> Refusal {
    let by = ChangeRef::new(
        change,
        "note-1",
        "2",
        "1",
        Origin::new("urn:uuid:other", "other", "", ""),
        ChangeKind::Update,
        Utc::from_millis(1),
    );
    let clash = FieldClash::new("secret", secret, "").on(record);
    Refusal::conflict("changed-since", Conflict::new(by, vec![clash]))
}
