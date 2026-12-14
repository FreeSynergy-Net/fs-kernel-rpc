//! The fake module of `handled.rs` and its world (split, 300-line rule).
//!
//! Pattern: Test double (Fake + Spy) - `Tiny` counts its units and keeps every stamp its handlers saw.

use crate::guarded_support::held::Held;
use fs_interfaces::decision::{Decide, Ruling};
use fs_interfaces::module::kinds;
use fs_interfaces::module::{
    Actor, Allowed, Applied, Ask, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert,
    CommandFacts, Context, Declaration, Denied, HiddenReason, ModuleRead, Page, PageQuery, Refusal,
    RightsRules, StepRef, Verdict,
};
use fs_interfaces::object::{Handler, Handlers, Keyed, Registry, Reply, Stamped};
use fs_interfaces::owner::fake::person;
use fs_rpc::handled::{Handled, Parts};
use fs_rpc::{Caller, Ports};
use fs_types::Utc;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// The yes of the rules.
fn yes() -> Verdict {
    Ruling::Yes(Allowed::new())
}

/// The no with `code`.
fn no(code: &str) -> Verdict {
    Ruling::No(Denied::parse(code).expect("a reason code"))
}

pub const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
pub const CREATE: &str = "note.create";
pub const SEAL: &str = "note.seal";
pub const CHANGE: &str = "018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9eaa";

pub type Asked = Arc<Mutex<Vec<(String, Utc)>>>;

/// What the test reads afterwards. The test keeps its own handle: `Handled` has no public way to its parts.
#[derive(Default)]
pub struct Spy {
    pub units: Cell<u32>,
    pub seen: RefCell<Vec<Stamped>>,
    pub asked: Asked,
    pub reverted_at: RefCell<Vec<Utc>>,
}

impl Spy {
    pub fn ran(&self) -> (u32, usize) {
        (self.units.get(), self.seen.borrow().len())
    }
}

/// Allows everything but a command on the record `no`.
pub struct Rules(Asked);

impl<'a> Decide<Ask<'a>> for Rules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'a>) -> Verdict {
        self.0
            .lock()
            .unwrap()
            .push((ask.command.to_owned(), ask.at));
        if ask.record == Some("no") {
            return no("no-right");
        }
        yes()
    }
}

impl RightsRules for Rules {
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

pub struct Keep(&'static str);

impl Keyed for Keep {
    fn key(&self) -> &str {
        self.0
    }
}

impl Handler<Rc<Spy>> for Keep {
    fn run<'a>(&'a self, state: &'a Rc<Spy>, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            state.seen.borrow_mut().push(sent.clone());
            Ok(Applied::default())
        })
    }
}

pub struct Tiny {
    rules: Rules,
    declared: Declaration,
    handlers: Handlers<Rc<Spy>>,
    pub spy: Rc<Spy>,
}

impl Tiny {
    /// Declares `note.create` and the people-only `note.seal`; has a handler for each of `handled`.
    pub fn new(spy: &Rc<Spy>, handled: &[&'static str]) -> Self {
        let mut handlers: Handlers<Rc<Spy>> = Registry::new();
        for key in handled {
            assert!(handlers.register(Box::new(Keep(key))).is_ok());
        }
        let declared = Declaration::of(vec![
            CommandFacts::new(CREATE, "Note", "Create"),
            CommandFacts::new(SEAL, "Note", "Update").for_people_only(),
        ])
        .expect("a declaration");
        Self {
            rules: Rules(spy.asked.clone()),
            declared,
            handlers,
            spy: spy.clone(),
        }
    }
}

pub fn none<T>() -> Result<T, Refusal> {
    Err(Refusal::saying(&kinds::UNSUPPORTED, "not in this test"))
}

impl ModuleRead for Tiny {
    fn level(&self) -> u32 {
        2
    }
    fn provider(&self) -> &str {
        "tiny"
    }
    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }
    fn declared(&self) -> &Declaration {
        &self.declared
    }
    async fn page(&self, _: &Context, _: PageQuery) -> Result<Page, Refusal> {
        none()
    }
    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        none()
    }
    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        none()
    }
    fn feed(&self, _: ChangeFeed) {}
}

impl Parts for Tiny {
    type Unit = Rc<Spy>;

    fn handlers(&self) -> &Handlers<Rc<Spy>> {
        &self.handlers
    }
    fn unit(&self, _: &Context) -> Rc<Spy> {
        self.spy.units.set(self.spy.units.get() + 1);
        self.spy.clone()
    }
    /// Every change of this fake was a `note.seal`; the module asks nobody about the sender, the wrapper did.
    async fn command_of(&self, _: &Context, _: &str) -> Result<Option<String>, Refusal> {
        Ok(Some(SEAL.to_owned()))
    }
    async fn revert(&self, _: ClearedRevert<'_>, _: StepRef, at: Utc) -> Result<Applied, Refusal> {
        self.spy.reverted_at.borrow_mut().push(at);
        Ok(Applied::default())
    }
}

pub fn world(actor: Actor) -> (Rc<Spy>, Held<Handled<Tiny>>) {
    let spy = Rc::new(Spy::default());
    let core = Handled::new(Tiny::new(&spy, &[CREATE, SEAL])).expect("the two sets are equal");
    let ports = Ports::new(
        move |_: &Caller| actor,
        |c: &Caller| (c.id() != "nobody").then(|| person(OWNER)),
    );
    (spy, Held::new(core, ports))
}
