//! The port to the store: what a word needs of the unit of work, and nothing else.
//!
//! Pattern: Ports and Adapters - the host's unit implements it over the object store (`write_by`); the kit rows use the in-memory
//! unit. One batch = one transaction = one undo unit. Deviation: none.

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::ChangeRef;
use fs_kernel_interfaces::object::Reply;
use fs_kernel_types::Reference;

use crate::copy::{CopyOf, Derived, Target};

/// The values of a record by field name; a field that takes several values has several texts (canonical texts of the basic type).
pub type Fields = BTreeMap<String, Vec<String>>;

/// A record as stored, with the facts about it the unit knows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stored {
    /// The id of the record.
    pub id: String,
    /// The revision these values were read at (the token a write expects).
    pub revision: String,
    /// The values.
    pub fields: Fields,
    /// The record is in the trash (the index field `trashed`).
    pub trashed: bool,
    /// The record is the anchor of the store ("me"): the store owner's own record.
    pub anchor: bool,
    /// The id of the anchor record of the store as the checked reference value (parsed once, at the unit's edge); `None`: the unit
    /// cannot tell or its text did not parse (then no fact about a reference to the anchor is built, the rule answers open and
    /// refuses). Default `None`; set it with [`Stored::with_anchor`].
    pub anchor_id: Option<Reference>,
    /// The record is archived (the index field `archived`): out of the default lists, still readable and linkable; not the trash.
    pub archived: bool,
    /// Where the record was copied from, as far as the asker may know.
    pub derived: Derived,
}

impl Stored {
    /// A stored record of `id` at `revision`.
    #[must_use]
    pub fn new(id: &str, revision: &str, fields: Fields) -> Self {
        Self {
            id: id.into(),
            revision: revision.into(),
            fields,
            ..Self::default()
        }
    }

    /// The same record, told which record is the anchor of the store (the checked reference value).
    #[must_use]
    pub fn with_anchor(mut self, anchor: Reference) -> Self {
        self.anchor_id = Some(anchor);
        self
    }
}

/// What one write of a batch does.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriteKind {
    /// A new record with these values; the unit gives the id.
    Create(Fields),
    /// These values replace the same fields of the record; the others stay.
    Update(Fields),
    /// The index field `trashed` is set (`true`) or cleared (`false`); one undoable write.
    Trash(bool),
    /// The record is removed from the store (its old image stays for the history).
    Remove,
    /// The index field `archived` is set (`true`) or cleared (`false`); one undoable write.
    Archive(bool),
    /// A new record that is a copy of another, with its new parts (one batch, the unit gives every id). ALWAYS ONE own-layer record
    /// (the asker's, with the merged values, even when the source is shipped by a package): `Copy` carries no layer argument, so no
    /// word can ask for another and none checks one.
    Copy(Box<CopyOf>),
}

/// One write of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Write {
    /// The record; `None` for a create.
    pub id: Option<String>,
    /// The revision the facts were read at: a different one now is a conflict, never a pass on stale facts.
    pub expect: Option<String>,
    /// What is done.
    pub kind: WriteKind,
}

impl Write {
    /// `kind` on the record `id` that was read at `expect`.
    #[must_use]
    pub fn on(id: &str, expect: &str, kind: WriteKind) -> Self {
        Self {
            id: Some(id.into()),
            expect: Some(expect.into()),
            kind,
        }
    }

    /// A new record.
    #[must_use]
    pub fn create(fields: Fields) -> Self {
        Self {
            id: None,
            expect: None,
            kind: WriteKind::Create(fields),
        }
    }

    /// A copy: the unit makes the new record and its parts.
    #[must_use]
    pub fn copy(of: CopyOf) -> Self {
        Self {
            id: None,
            expect: None,
            kind: WriteKind::Copy(Box::new(of)),
        }
    }
}

/// Pattern: Ports and Adapters - the unit of work of ONE request over the store of the module (the port the words write through).
pub trait RecordUnit {
    /// The record `id`, trashed or not; `None`: there is none.
    fn get<'a>(&'a self, id: &'a str) -> Reply<'a, Option<Stored>>;

    /// All writes of the batch or none: ONE change (one undo unit). A write whose `expect` is not the revision now makes the whole
    /// batch refuse with `conflict`; nothing is written then.
    fn write(&self, batch: Vec<Write>) -> Reply<'_, ChangeRef>;

    /// Forget the old images of `id` for good (after it was removed).
    fn purge<'a>(&'a self, id: &'a str) -> Reply<'a, ()>;

    /// Whether the asker may read EVERY field of the record `id` (a copy of a record with one hidden field is refused whole). A
    /// unit that cannot tell answers `false`: the default fails closed, so no copy is ever made on a guess.
    fn readable<'a>(&'a self, _id: &'a str) -> Reply<'a, bool> {
        Box::pin(async { Ok(false) })
    }

    /// The existing object `to`, only if the asker may read it and it is not in the trash. Hidden, deleted and never there are the
    /// SAME answer (`None`: no oracle). The default fails closed: nothing can be linked.
    fn target<'a>(&'a self, _to: &'a Reference) -> Reply<'a, Option<Target>> {
        Box::pin(async { Ok(None) })
    }
}
