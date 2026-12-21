//! The unit in memory: the double of the kit rows and of the workbench.
//!
//! Pattern: Test double (Fake) - one batch is all-or-nothing and one undo unit; a write with a stale `expect` refuses with
//! `conflict` and changes nothing; a removed record keeps its old image until it is purged.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::cell::RefCell;
use std::collections::BTreeMap;

use fs_kernel_interfaces::module::{ChangeKind, ChangeRef, Origin, Refusal, kinds};
use fs_kernel_interfaces::object::Reply;
use fs_types::{BasicValue, Reference, Utc};

use crate::{RecordUnit, Stored, Write, WriteKind};

#[derive(Clone, Default)]
struct World {
    live: BTreeMap<String, Stored>,
    gone: BTreeMap<String, Stored>,
    counter: u64,
}

/// An in-memory unit. Ids are `urn:memory:r1`, `urn:memory:r2` ...; a revision is the number of the batch that wrote the record last.
#[derive(Default)]
pub struct MemoryUnit {
    world: RefCell<World>,
    undo: RefCell<Vec<(String, World)>>,
    anchor: RefCell<Option<String>>,
}

fn conflict() -> Refusal {
    Refusal::saying(&kinds::CONFLICT, "the record changed")
}

impl MemoryUnit {
    /// An empty unit.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The record `id` is the anchor of the store.
    pub fn anchored(&self, id: &str) {
        *self.anchor.borrow_mut() = Some(id.into());
    }

    /// Put a record in without a change (the state a test starts from).
    pub fn seed(&self, id: &str, fields: crate::Fields) {
        self.world
            .borrow_mut()
            .live
            .insert(id.into(), Stored::new(id, "0", fields));
    }

    /// How many records are live (trashed ones too).
    #[must_use]
    pub fn live(&self) -> usize {
        self.world.borrow().live.len()
    }

    /// Whether the old images of `id` are still kept.
    #[must_use]
    pub fn keeps_image(&self, id: &str) -> bool {
        self.world.borrow().gone.contains_key(id)
    }

    /// Take the last change back (the whole batch); `false`: it is not the last one.
    pub fn undo_last(&self, change: &ChangeRef) -> bool {
        let mut log = self.undo.borrow_mut();
        let Some((activity, before)) = log.pop() else {
            return false;
        };
        if activity == change.activity {
            *self.world.borrow_mut() = before;
            true
        } else {
            log.push((activity, before));
            false
        }
    }

    fn apply(&self, batch: &[Write]) -> Result<ChangeRef, Refusal> {
        let before = self.world.borrow().clone();
        let mut world = before.clone();
        world.counter += 1;
        let batch_no = world.counter.to_string();
        let mut first: Option<(String, ChangeKind)> = None;
        for write in batch {
            let (id, kind) = match (&write.id, &write.kind) {
                (None, WriteKind::Create(fields)) => {
                    world.counter += 1;
                    let id = format!("urn:memory:r{}", world.counter);
                    world
                        .live
                        .insert(id.clone(), Stored::new(&id, &batch_no, fields.clone()));
                    (id, ChangeKind::Create)
                }
                (Some(id), kind) => {
                    let found = world.live.get_mut(id).ok_or_else(conflict)?;
                    if write.expect.as_deref().is_some_and(|e| e != found.revision) {
                        return Err(conflict());
                    }
                    found.revision.clone_from(&batch_no);
                    let done = match kind {
                        WriteKind::Update(fields) => {
                            found.fields.extend(fields.clone());
                            ChangeKind::Update
                        }
                        WriteKind::Trash(to) => {
                            found.trashed = *to;
                            ChangeKind::Update
                        }
                        WriteKind::Remove => {
                            let old = world.live.remove(id).expect("found above");
                            world.gone.insert(id.clone(), old);
                            ChangeKind::Delete
                        }
                        WriteKind::Create(_) => return Err(conflict()),
                    };
                    (id.clone(), done)
                }
                (None, _) => return Err(conflict()),
            };
            first.get_or_insert((id, kind));
        }
        let (object, kind) = first.ok_or_else(conflict)?;
        let activity = format!("a{batch_no}");
        let change = ChangeRef::new(
            &activity,
            &object,
            &batch_no,
            "",
            Origin::new("urn:memory:person", "memory", "memory", "memory"),
            kind,
            Utc::from_millis(0),
        );
        self.undo.borrow_mut().push((activity, before));
        *self.world.borrow_mut() = world;
        Ok(change)
    }
}

impl RecordUnit for MemoryUnit {
    fn get<'a>(&'a self, id: &'a str) -> Reply<'a, Option<Stored>> {
        Box::pin(async move {
            let mut found = self.world.borrow().live.get(id).cloned();
            if let Some(stored) = found.as_mut() {
                let anchor = self.anchor.borrow();
                stored.anchor = anchor.as_deref() == Some(id);
                // parsed once, here at the edge: text that is no reference leaves it `None` (no fact, the rule refuses)
                stored.anchor_id = anchor.as_deref().and_then(|t| Reference::parse(t).ok());
            }
            Ok(found)
        })
    }

    fn write(&self, batch: Vec<Write>) -> Reply<'_, ChangeRef> {
        Box::pin(async move { self.apply(&batch) })
    }

    fn purge<'a>(&'a self, id: &'a str) -> Reply<'a, ()> {
        Box::pin(async move {
            self.world.borrow_mut().gone.remove(id);
            Ok(())
        })
    }
}
