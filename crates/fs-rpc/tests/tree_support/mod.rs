//! A module that keeps records with a parent field, for the tree and the read link.
//!
//! Pattern: Test double (Fake module) + Factory Method (its door).
#![allow(
    dead_code,
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err // `Refusal` is the contract's own value
)]

use fs_interfaces::module::kinds;
use fs_interfaces::object::Keyed as _;
use std::rc::Rc;

use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::module::{
    Actor, Allowed, Applied, Ask, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert,
    Context, Declaration, Denied, HiddenReason, ModuleCore, ModuleRead, Page, PageQuery,
    RecordView, Refusal, RightsRules, StepRef, Value, Verdict,
};
use fs_interfaces::object::{Disclosure, Dispatch, Link, Node, ObjectRef, Stamped, TreeAsk};
use fs_interfaces::owner::fake::person;
use fs_kernel_rights::RecordKinds;
use fs_rpc::{Caller, Guarded, Ports, READ_COMMAND};
use fs_types::{CheckedName, KindName, PersonRef, Utc};

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no with `code`.
fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

pub const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
pub const SECOND: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e02";
pub const FORM: &str = "offer@1.0.0";
pub const OFFER: &str = "SoftwareOffer";
pub const SOURCE: &str = "Source";
/// More children than one answer gives.
pub const WIDE: usize = 200;

pub fn kind(name: &str) -> KindName {
    KindName::parse(name).expect("a kind")
}

/// The second person does not see `struck`, nor the parent field of `loose`.
pub struct Rules;

impl<'a> Decide<Ask<'a>> for Rules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        let second = *ask.who.person() == person(SECOND);
        if second && ask.command == READ_COMMAND && ask.record == Some("struck") {
            return no("no-read");
        }
        yes()
    }
}

impl RightsRules for Rules {
    fn hidden(&self, who: &Context, record: &str, field: &str) -> Option<HiddenReason> {
        let second = *who.person() == person(SECOND);
        (second && record == "loose" && field == "parent").then_some(HiddenReason::NoRight)
    }
}

/// Records with an id and a parent; `source-*` are no offers.
pub struct Kinds;

impl RecordKinds for Kinds {
    fn kind_of(&self, record: &str) -> Option<KindName> {
        Some(kind(if record.starts_with("source") {
            SOURCE
        } else {
            OFFER
        }))
    }
}

pub struct Store {
    rules: Box<dyn RightsRules>,
    declared: Declaration,
}

fn record(id: &str, parent: &str) -> RecordView {
    let mut r = RecordView::default();
    id.clone_into(&mut r.id);
    r.values = vec![Value::new("name", id), Value::new("title", "t")];
    if !parent.is_empty() {
        r.values.push(Value::new("parent", parent));
    }
    r
}

fn records() -> Vec<RecordView> {
    let mut out = vec![
        // `ring` and `back` are each other's parent.
        record("ring", "back"),
        record("back", "ring"),
        record("root", ""),
        record("struck", "root"),
        record("loose", "root"),
        record("wide", ""),
        record("source-1", ""),
    ];
    out.extend((0..WIDE).map(|n| record(&format!("w{n:03}"), "wide")));
    out
}

impl ModuleRead for Store {
    fn level(&self) -> u32 {
        3
    }
    fn provider(&self) -> &str {
        "test.store"
    }
    fn rules(&self) -> &dyn RightsRules {
        self.rules.as_ref()
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    async fn page(&self, _: &Context, _: PageQuery) -> Result<Page, Refusal> {
        let mut page = Page::default();
        page.records = records();
        Ok(page)
    }
    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "no blob"))
    }
    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }
    fn feed(&self, _: ChangeFeed) {}
}

impl ModuleCore for Store {
    async fn apply(&self, _: &Stamped) -> Result<Applied, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "read only"))
    }
    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, _: Utc) -> Result<Applied, Refusal> {
        Err(Refusal::saying(&kinds::UNSUPPORTED, "read only"))
    }
}

pub fn ports() -> Ports {
    Ports::new(
        |_: &Caller| Actor::Person,
        |c: &Caller| -> Option<PersonRef> {
            Some(person(if c.id() == "second" { SECOND } else { OWNER }))
        },
    )
}

pub fn guarded(rules: impl RightsRules + 'static, ports: Ports) -> Guarded<Store> {
    let store = Store {
        rules: Box::new(rules),
        declared: Declaration::default(),
    };
    Guarded::new(store, ports)
}

pub fn link(g: &Guarded<Store>, who: &str) -> impl Link + use<> {
    g.linked(g.ports().seat(&Caller::new(who, None), None).map(Rc::new))
}

pub fn ask(root: &str, depth: u32) -> TreeAsk {
    TreeAsk::new(
        &ObjectRef::new(kind(OFFER), root),
        FORM,
        depth,
        Disclosure::everything(),
    )
}

pub fn ids(node: &Node) -> Vec<&str> {
    node.children.iter().map(|c| c.id.as_str()).collect()
}

pub async fn refusal(link: &dyn Dispatch, ask: TreeAsk) -> String {
    link.tree(ask)
        .await
        .map_or_else(|no| no.kind().key().to_owned(), |_| "served".to_owned())
}
