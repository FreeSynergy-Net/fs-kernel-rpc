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
pub mod held;
pub mod people_only;
pub mod rules;
pub mod scope;
pub mod undo;

pub use rules::Rules;

use std::{cell::RefCell, collections::HashMap};

use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangeKind, ChangePage, ChangeRef, ChangesQuery, ClearedRevert,
    CommandFacts, Conflict, Context, Declaration, FeedBreak, FieldClash, Follow, Invocation,
    ModuleCore, ModuleRead, Origin, Page, PageQuery, RecordView, Refusal, RightsRules, StepRef,
    Value,
};
use fs_interfaces::object::Stamped;
use fs_types::{BasicValue, Utc};

pub const CREATE: &str = "note.create";
pub const SET: &str = "note.set";
/// Declared, and listed by no permit of any test.
pub const UNLISTED: &str = "note.unlisted";
/// Declared for people only.
pub const SEAL: &str = "note.seal";
/// Declared as the read word `list`.
pub const LIST: &str = "note.list";

pub fn declaration() -> Declaration {
    let fact = |key, activity| CommandFacts::new(key, "Note", activity);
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

impl ModuleRead for Notes {
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    fn level(&self) -> u32 {
        2
    }
    fn provider(&self) -> &str {
        self.provider
    }
    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }

    async fn page(&self, _: &Context, q: PageQuery) -> Result<Page, Refusal> {
        self.spy.page()?;
        let notes = self.notes.borrow();
        let mut ids: Vec<&String> = notes.keys().collect();
        ids.sort();
        let mut page = Page::default();
        page.may = vec![CREATE.into(), SET.into()];
        page.records = ids
            .into_iter()
            .map(|id| {
                let n = &notes[id];
                let mut r = RecordView::default();
                r.id = id.clone();
                r.may = vec![SET.into()];
                r.values = vec![Value::new("text", &n.text), Value::new("secret", &n.secret)];
                r
            })
            .collect();
        self.spy.paginate(&mut page, &q.cursor);
        Ok(page)
    }

    async fn blob(&self, _: &Context, record: &str, field: &str) -> Result<Blob, Refusal> {
        self.spy.blob(record, field)?;
        let mut b = Blob::default();
        b.media_type = "text/plain".into();
        b.bytes = b"scribble".to_vec();
        Ok(b)
    }

    async fn changes(&self, cx: &Context, q: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.queries.borrow_mut().push(q.clone());
        let mut page = ChangePage::default();
        page.changes = self
            .log
            .borrow()
            .iter()
            .filter(|c| q.run.is_empty() && c.origin.program() == cx.claimed().program)
            .cloned()
            .collect();
        if self.huge_change.get() {
            page.changes.push(ChangeRef::new(
                &"a".repeat(33 * 1024 * 1024),
                "note-1",
                "1",
                "",
                Origin::new("", "", "", ""),
                ChangeKind::Create,
                Utc::from_millis(1),
            ));
        }
        Ok(page)
    }

    fn feed(&self, sink: ChangeFeed) {
        self.spy.calls.borrow_mut().push("feed");
        self.sinks.borrow_mut().push(sink);
    }

    fn on_feed_break(&self, sink: FeedBreak) {
        self.spy.calls.borrow_mut().push("break");
        self.spy.breaks.borrow_mut().push(sink);
    }

    async fn resolve_scope(&self, _: &Context, _: &str, scope: &str) -> Result<String, Refusal> {
        self.spy.resolve(scope)
    }

    /// Form `notes@1.0.0` (or empty = all); a scope is the id of one note (empty = all).
    fn follows(&self, _: &Context, form: &str, scope: &str) -> Result<Follow, Refusal> {
        if !form.is_empty() && form != "notes@1.0.0" {
            let mut r = Refusal::default();
            r.kind = "unknown-form".into();
            r.status = 404;
            return Err(r);
        }
        self.spy.followed.borrow_mut().push(scope.to_owned());
        if scope.is_empty() {
            return Ok(Follow::all());
        }
        let scope = scope.to_owned();
        Ok(Follow::by(move |c| c.object == scope))
    }
}

impl ModuleCore for Notes {
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        let (cx, cmd) = (sent.who(), &sent.command().what);
        self.applied.borrow_mut().push(cx.clone());
        self.sent.borrow_mut().push(sent.clone());
        let (id, rev, kind) = if cmd.command == CREATE {
            let id = format!("note-{}", self.notes.borrow().len() + 1);
            self.rules
                .owners
                .lock()
                .unwrap()
                .insert(id.clone(), cx.person().clone());
            self.notes.borrow_mut().insert(
                id.clone(),
                Note {
                    text: value(cmd, "text").unwrap_or_default().into(),
                    secret: value(cmd, "secret").unwrap_or_default().into(),
                    rev: 1,
                },
            );
            (id, 1, ChangeKind::Create)
        } else {
            let id = cmd.record.clone().unwrap_or_default();
            let mut notes = self.notes.borrow_mut();
            let Some(note) = notes.get_mut(&id) else {
                let mut r = Refusal::default();
                r.kind = "unknown-record".into();
                r.status = 404;
                return Err(r);
            };
            if let Some(expect) = &cmd.expect {
                if *expect != note.rev.to_string() {
                    let by_object = self
                        .conflict_by
                        .borrow()
                        .clone()
                        .unwrap_or_else(|| id.clone());
                    let by = ChangeRef::new(
                        "00000000-0000-7000-8000-0000000000ff",
                        &by_object,
                        &note.rev.to_string(),
                        expect,
                        Origin::new("urn:uuid:other", "other", "", ""),
                        ChangeKind::Update,
                        Utc::from_millis(1),
                    );
                    let clash = if let Some(mine) = value(cmd, "secret") {
                        FieldClash::new("secret", &note.secret, mine)
                            .on(&self.spy.record_named(&id))
                    } else {
                        FieldClash::new("text", &note.text, value(cmd, "text").unwrap_or_default())
                            .on(&self.spy.record_named(&id))
                    };
                    return Err(Refusal::conflict(
                        "changed-since",
                        Conflict::new(by, vec![clash]),
                    ));
                }
            }
            note.text = value(cmd, "text").unwrap_or_default().into();
            note.rev += 1;
            (id, note.rev, ChangeKind::Update)
        };
        let change = self.change(cx, &id, rev, kind);
        self.log.borrow_mut().push(change.clone());
        self.announce(&change);
        let mut applied = Applied::default();
        applied.record = id;
        applied.change = Some(change);
        Ok(applied)
    }

    async fn command_of(&self, _: &Context, change: &str) -> Result<Option<String>, Refusal> {
        self.undo.asked.set(self.undo.asked.get() + 1);
        if self.undo.lookup_fails.get() {
            return Err(undo::secret_conflict(
                change,
                &self.notes.borrow()["note-1"].secret,
                &self.spy.record_named("note-1"),
            ));
        }
        Ok(self.undo.made_by.borrow().clone())
    }

    async fn revert(
        &self,
        cleared: ClearedRevert<'_>,
        _: StepRef,
        _: Utc,
    ) -> Result<Applied, Refusal> {
        let (cx, change) = (cleared.cx(), cleared.change());
        self.undo.reverted.set(self.undo.reverted.get() + 1);
        if self.revert_conflict.get() {
            return Err(undo::secret_conflict(
                change,
                &self.notes.borrow()["note-1"].secret,
                &self.spy.record_named("note-1"),
            ));
        }
        let mut applied = Applied::default();
        applied.text = format!("reverted {change} for {}", cx.claimed().program);
        Ok(applied)
    }
}
