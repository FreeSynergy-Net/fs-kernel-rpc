//! A recording notes module for the tests of `Guarded`: owners, a hidden field, revisions, a conflict, a change feed.
//!
//! Pattern: Test double (Fake + Spy) - it records every ask of its rules and every context its `apply` saw.
#![allow(
    dead_code,
    clippy::field_reassign_with_default,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::collapsible_if,
    clippy::struct_field_names,
    clippy::assigning_clones
)]

pub mod client;
pub mod clock;
pub mod held;
mod module;
pub mod people_only;
pub mod rules;
pub mod scope;
pub mod undo;

pub use rules::Rules;

use crate::typed_support::facts;
use std::{cell::RefCell, collections::HashMap};

use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangeKind, ChangePage, ChangeRef, ChangesQuery, ClearedRevert,
    Conflict, Context, Declaration, FeedBreak, FieldClash, Follow, Invocation, ModuleCore,
    ModuleRead, Origin, Page, PageQuery, PulledBlob, RecordView, Refusal, RightsRules, StepRef,
    Value,
};
use fs_kernel_interfaces::object::Stamped;
use fs_kernel_types::{BasicValue, Utc};

pub const CREATE: &str = "note.create";
pub const SET: &str = "note.set";
/// Declared, and listed by no permit of any test.
pub const UNLISTED: &str = "note.unlisted";
/// Declared for people only.
pub const SEAL: &str = "note.seal";
/// Declared as the read word `list`.
pub const LIST: &str = "note.list";

pub fn declaration() -> Declaration {
    let fact = |key, activity| facts(key, "Note", activity);
    Declaration::of(vec![
        fact(CREATE, "Create"),
        fact(SET, "Update"),
        fact(UNLISTED, "Update"),
        fact(SEAL, "Update").for_people_only(),
        fact(LIST, "Read").reading("list"),
    ])
    .expect("the declaration of the notes")
}

struct Note {
    text: String,
    secret: String,
    rev: u32,
}

pub struct Notes {
    pub rules: Rules,
    notes: RefCell<HashMap<String, Note>>,
    log: RefCell<Vec<ChangeRef>>,
    sinks: RefCell<Vec<ChangeFeed>>,
    /// How often `apply` ran, and the contexts it saw.
    pub applied: RefCell<Vec<Context>>,
    /// What `apply_with_blob` pulled, with the stamp it was handed.
    pub blobs: RefCell<Vec<(Stamped, Vec<u8>)>>,
    /// The stamps `apply` was handed, whole.
    pub sent: RefCell<Vec<Stamped>>,
    pub declared: Declaration,
    /// The provider key.
    pub provider: &'static str,
    /// The `changes` queries the module received (what the wrapper passed on).
    pub queries: RefCell<Vec<ChangesQuery>>,
    /// `revert` answers with a conflict on the secret of the first note (a spy for `scrub`).
    pub revert_conflict: std::cell::Cell<bool>,
    /// `by` of a conflict at `apply` names the change of THIS record instead of the record of the call.
    pub conflict_by: RefCell<Option<String>>,
    /// `changes` also answers one change of `note-1` with a 33 MB activity text (heavier than the answer limit).
    pub huge_change: std::cell::Cell<bool>,
    pub spy: scope::Spy, // scope, feed break, conflict record (Stufe 4 V2)
    pub undo: undo::Undo,
}

impl Notes {
    pub fn new(rules: Rules) -> Self {
        Self {
            rules,
            notes: RefCell::default(),
            log: RefCell::default(),
            sinks: RefCell::default(),
            applied: RefCell::default(),
            blobs: RefCell::default(),
            sent: RefCell::default(),
            declared: declaration(),
            provider: "test.notes",
            queries: RefCell::default(),
            revert_conflict: std::cell::Cell::default(),
            conflict_by: RefCell::default(),
            huge_change: std::cell::Cell::default(),
            spy: scope::Spy::default(),
            undo: undo::Undo::default(),
        }
    }

    fn change(&self, cx: &Context, object: &str, rev: u32, kind: ChangeKind) -> ChangeRef {
        let n = self.log.borrow().len() + 1;
        let id = format!("00000000-0000-7000-8000-{n:012}");
        let origin = Origin::new(
            &cx.person().id.canonical(),
            &cx.claimed().program,
            &cx.claimed().instance,
            &cx.claimed().device,
        );
        let before = if rev > 1 {
            (rev - 1).to_string()
        } else {
            String::new()
        };
        ChangeRef::new(
            &id,
            object,
            &rev.to_string(),
            &before,
            origin,
            kind,
            Utc::from_millis(1),
        )
    }

    /// Tell every sink; no borrow of the module's own state is held while they run (the contract of `ChangeFeed`).
    fn announce(&self, change: &ChangeRef) {
        for sink in self.sinks.borrow().iter() {
            sink(change);
        }
    }
}

fn value<'a>(inv: &'a Invocation, path: &str) -> Option<&'a str> {
    inv.args
        .iter()
        .find(|v| v.path == path)
        .map(|v| v.text.as_str())
}

/// The rules of a conformance report (failed or skipped) whose name starts with `prefix`.
pub fn starting<T: AsRef<str>>(lines: &[T], prefix: &str) -> Vec<String> {
    let all = lines.iter().map(AsRef::as_ref);
    all.filter(|l| l.starts_with(prefix))
        .map(str::to_owned)
        .collect()
}
