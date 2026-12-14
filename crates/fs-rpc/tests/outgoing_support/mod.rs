//! The module of `guarded_outgoing.rs` and the table of the exits of the door.
//!
//! Pattern: Test double (Fake module, Fake of the port `Permits`) + one table of exits.
#![allow(clippy::field_reassign_with_default)] // the values are `#[non_exhaustive]`

use crate::typed_support::{facts, key, keys, kind};
use fs_interfaces::object::Keyed as _;
use std::cell::Cell;
use std::rc::Rc;

use capnp::capability::FromClientHook;
use fs_interfaces::common_capnp::problem;
use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::formsource_capnp::{conflict, form_source};
use fs_interfaces::module::kinds;
use fs_interfaces::module::{
    Allowed, Applied, Ask, Blob, ChangeFeed, ChangeKind, ChangePage, ChangeRef, ChangesQuery,
    ClearedRevert, Conflict, Context, Declaration, Denied, FieldClash, Follow, HiddenReason,
    ModuleCore, ModuleRead, Origin, Page, PageQuery, RecordView, Refusal, RightsRules, StepRef,
    Verdict,
};
use fs_interfaces::object::{
    Budget, Command, DEPTH, Dispatch, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS, Stamped,
};
use fs_rpc::{Caller, START_COMMAND};
use fs_types::Utc;

use crate::guarded_support::client::watch_in;
use crate::guarded_support::held::Held;

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

pub const DO: &str = "odd.do";
const SECRET: &str = "inner-secret";
/// Empty or blank kind, or a status that is no error.
pub const HALF: [(&str, u16); 6] = [
    ("", 0),
    ("", 403),
    ("  ", 404),
    ("rejected", 200),
    ("rejected", 399),
    ("rejected", 600),
];

pub fn declared() -> Declaration {
    Declaration::of(vec![facts(DO, "Odd", "Update")]).expect("declared")
}

struct Everything;

impl<'a> Decide<Ask<'a>> for Everything {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _: &Ask<'a>) -> Verdict {
        yes()
    }
}

impl RightsRules for Everything {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

/// Lists a key it never declared; with `bad` set every call refuses with that kind and status.
pub struct Odd {
    pub bad: Cell<Option<(&'static str, u16)>>,
    /// Only `follows` refuses (it stands behind `resolve_scope`).
    follows_only: Cell<bool>,
    declared: Declaration,
}

impl Default for Odd {
    fn default() -> Self {
        Self {
            bad: Cell::new(None),
            follows_only: Cell::new(false),
            declared: declared(),
        }
    }
}

impl Odd {
    fn refusal(&self) -> Option<Refusal> {
        let (kind, status) = self.bad.get()?;
        let by = ChangeRef::new(
            "00000000-0000-7000-8000-0000000000ff",
            "r1",
            "2",
            "1",
            Origin::new("", "", "", ""),
            ChangeKind::Update,
            Utc::from_millis(1),
        );
        let clash = FieldClash::new("text", SECRET, "mine").on("r1");
        let conflict = Conflict::new(by, vec![clash]);
        Some(Refusal::from_wire(kind, status, SECRET, Some(conflict)))
    }

    fn check(&self) -> Result<(), Refusal> {
        match self.refusal() {
            Some(r) if !self.follows_only.get() => Err(r),
            _ => Ok(()),
        }
    }
}

impl ModuleRead for Odd {
    fn level(&self) -> u32 {
        2
    }
    fn provider(&self) -> &str {
        "test.odd"
    }
    fn rules(&self) -> &dyn RightsRules {
        &Everything
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    async fn page(&self, _: &Context, _: PageQuery) -> Result<Page, Refusal> {
        self.check()?;
        let may = vec![
            DO.to_owned(),
            "odd.ghost".to_owned(),
            "form.read".to_owned(),
        ];
        let mut record = RecordView::default();
        record.id = "r1".into();
        record.may.clone_from(&may);
        let mut page = Page::default();
        page.may = may;
        page.records = vec![record];
        Ok(page)
    }
    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        self.check()?;
        Ok(Blob::default())
    }
    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        self.check()?;
        Ok(ChangePage::default())
    }
    fn feed(&self, _: ChangeFeed) {}
    async fn resolve_scope(&self, _: &Context, _: &str, scope: &str) -> Result<String, Refusal> {
        self.check()?;
        Ok(scope.to_owned())
    }
    fn follows(&self, _: &Context, _: &str, _: &str) -> Result<Follow, Refusal> {
        self.refusal().map_or_else(|| Ok(Follow::all()), Err)
    }
}

impl ModuleCore for Odd {
    async fn apply(&self, _: &Stamped) -> Result<Applied, Refusal> {
        self.check()?;
        Ok(Applied::default())
    }
    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(Some(DO.to_owned()))
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        self.check()?;
        Ok(Applied::default())
    }
}

/// What an exit let out: the whole text a caller can read of it.
#[derive(Debug)]
pub struct Left {
    kind: String,
    status: Option<u16>,
    detail: String,
    conflict: bool,
}

impl Left {
    /// The word and the status, nothing of what the module said besides.
    pub fn is_bare(&self, kind: &str, status: u16) -> bool {
        self.kind.contains(kind)
            && self.status.is_none_or(|s| s == status)
            && !self.detail.contains(SECRET)
            && !self.conflict
    }

    pub fn is(&self, kind: &str, status: u16) -> bool {
        self.kind.contains(kind)
            && self.status.is_none_or(|s| s == status)
            && self.detail.contains(SECRET)
    }
}

/// An RPC exception: its text carries the problem.
fn exception<T>(answer: Result<T, capnp::Error>) -> Left {
    let text = answer.err().map(|e| e.to_string()).unwrap_or_default();
    Left {
        kind: text.clone(),
        status: None,
        detail: text,
        conflict: false,
    }
}

fn answered(p: problem::Reader<'_>, c: Option<conflict::Reader<'_>>) -> Left {
    let text = |t: capnp::Result<capnp::text::Reader<'_>>| t.unwrap().to_string().unwrap();
    Left {
        kind: text(p.get_type()),
        status: Some(p.get_status()),
        // Everything a caller reads besides the type and the status.
        detail: format!("{} {}", text(p.get_title()), text(p.get_detail())),
        conflict: c.is_some(),
    }
}

/// A whole refusal keeps its conflict where the answer has room for one; `invoke` has none.
async fn writes(c: &form_source::Client) -> Vec<(&'static str, Left)> {
    let mut req = c.invoke_request();
    req.get().set_command(DO);
    let r = req.send().promise.await.expect("answered");
    let a = r.get().unwrap();
    let invoke = answered(a.get_problem().unwrap(), None);

    let mut req = c.invoke_if_request();
    req.get().set_command(DO);
    let r = req.send().promise.await.expect("answered");
    let a = r.get().unwrap();
    let held = a.has_conflict().then(|| a.get_conflict().unwrap());
    let invoke_if = answered(a.get_problem().unwrap(), held);

    let mut req = c.revert_request();
    req.get().init_change().set_lo(1);
    let r = req.send().promise.await.expect("answered");
    let a = r.get().unwrap();
    let held = a.has_conflict().then(|| a.get_conflict().unwrap());
    let revert = answered(a.get_problem().unwrap(), held);
    vec![
        ("invoke", invoke),
        ("invoke_if", invoke_if),
        ("revert", revert),
    ]
}

/// Every call of the wire that can end in a refusal of the module. `blob` is not one: whatever the module says there
/// leaves as the ONE refusal of `blob` ([`refused_blob`]).
pub async fn exits(g: &Held<Odd>) -> Vec<(&'static str, Left)> {
    let door = g.connect(&Caller::new("alice", None));
    let c: form_source::Client = FromClientHook::new(door.client.hook);
    let mut out = writes(&c).await;
    let mut req = c.page_request();
    req.get().set_form("odd@1.0.0");
    out.push(("page", exception(req.send().promise.await)));
    out.push((
        "changes",
        exception(c.changes_request().send().promise.await),
    ));
    out.push(("watch", exception(watch_in(&c, "").await.2)));
    g.core().follows_only.set(true);
    out.push(("watch, follows", exception(watch_in(&c, "").await.2)));
    g.core().follows_only.set(false);
    out
}

/// The text of the refusal of a `blob`.
pub async fn refused_blob(g: &Held<Odd>) -> String {
    let door = g.connect(&Caller::new("alice", None));
    let c: form_source::Client = FromClientHook::new(door.client.hook);
    let mut req = c.blob_request();
    req.get().set_record("r1");
    req.get().set_field("text");
    exception(req.send().promise.await).detail
}

/// The same module over the linked link.
pub async fn linked_exits(g: &Held<Odd>) -> Vec<(&'static str, Left)> {
    let seat = g.ports().seat(&Caller::new("alice", None), None);
    let link = g.linked(seat.map(Rc::new));
    let left = |r: Refusal| Left {
        kind: r.kind().key().to_owned(),
        status: Some(r.status().code()),
        detail: r.detail().to_owned(),
        conflict: r.clash().is_some(),
    };
    let send = link
        .send(Command::new(kind("Odd"), "Update", &key(DO)))
        .await;
    let mut query = PageQuery::default();
    query.form = "odd@1.0.0".into();
    let page = link.page(&kind("Odd"), query).await;
    vec![
        ("linked send", left(send.expect_err("refused"))),
        ("linked page", left(page.expect_err("refused"))),
    ]
}

pub fn profile(name: &str) -> ProfileRef {
    ProfileRef::named(name).expect("a name")
}

/// The store of profiles: `starts` may start runs; `broken` refuses half-filled.
pub struct Store;

impl Permits for Store {
    fn permit<'a>(&'a self, asked: &'a ProfileRef) -> Reply<'a, Permit> {
        let answer = if asked.name() == "starts" {
            let budget = Budget::of([(STEPS, 9), (SECONDS, 3600), (DEPTH, 9)]);
            Ok(Permit::of(keys([START_COMMAND]), Vec::new(), budget).expect("a permit"))
        } else {
            Err(Refusal::saying(&kinds::INTERNAL, ""))
        };
        Box::pin(std::future::ready(answer))
    }
}
