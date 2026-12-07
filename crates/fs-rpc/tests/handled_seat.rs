//! The generic core stamps only for a living seat of its own wrapper (row H9), and looks a command up before it makes a
//! unit of work (rows H1, H4). The positive case in the same test is the counter-proof: the refusal is not a blanket one.
//!
//! Pattern: Test double (Fake + Spy) - `Tiny` counts its units and records the sender its one handler saw.
#![allow(
    clippy::unused_async_trait_impl,
    clippy::unnecessary_literal_bound,
    clippy::result_large_err,
    clippy::assigning_clones,
    clippy::field_reassign_with_default
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use fs_interfaces::module::{
    Actor, Applied, Ask, Blob, Caller as WhoCaller, ChangeFeed, ChangePage, ChangesQuery,
    Connection, Context, HiddenReason, Invocation, ModuleCore, Page, PageQuery, Refusal,
    RightsRules, StepRef, Verdict,
};
use fs_interfaces::object::{Handler, Handlers, Keyed, Registry, Reply, Stamped};
use fs_interfaces::owner::fake::person;
use fs_rpc::handled::{CommandFacts, Parts};
use fs_rpc::{Caller, Guarded, Ports};
use fs_types::BasicValue;

const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
const KEY: &str = "note.create";

struct AllowAll;

impl RightsRules for AllowAll {
    fn may(&self, _: &Ask<'_>) -> Verdict {
        Verdict::Allow
    }
    fn hidden(&self, _: &Context, _: &str, _: &str) -> Option<HiddenReason> {
        None
    }
}

/// What the test reads afterwards: how many units of work were made, and the person of every stamp the handler saw.
/// The test keeps its own handle: `Handled` has no public way to its parts.
#[derive(Default)]
struct Spy {
    units: Cell<u32>,
    seen: RefCell<Vec<String>>,
}

impl Spy {
    fn ran(&self) -> (u32, usize) {
        (self.units.get(), self.seen.borrow().len())
    }
}

struct Create;

impl Keyed for Create {
    fn key(&self) -> &str {
        KEY
    }
}

impl Handler<Rc<Spy>> for Create {
    fn run<'a>(&'a self, state: &'a Rc<Spy>, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            state
                .seen
                .borrow_mut()
                .push(sent.who().person.id.canonical());
            Ok(Applied::default())
        })
    }
}

struct Tiny {
    rules: AllowAll,
    handlers: Handlers<Rc<Spy>>,
    spy: Rc<Spy>,
}

impl Tiny {
    fn new(spy: &Rc<Spy>) -> Self {
        let mut handlers: Handlers<Rc<Spy>> = Registry::new();
        assert!(handlers.register(Box::new(Create)).is_ok());
        Self {
            rules: AllowAll,
            handlers,
            spy: spy.clone(),
        }
    }
}

fn none<T>() -> Result<T, Refusal> {
    Err(Refusal::of("unsupported", 501, "not in this test"))
}

impl Parts for Tiny {
    type Unit = Rc<Spy>;

    fn level(&self) -> u32 {
        2
    }
    fn provider(&self) -> &str {
        "tiny"
    }
    fn rules(&self) -> &dyn RightsRules {
        &self.rules
    }
    fn handlers(&self) -> &Handlers<Rc<Spy>> {
        &self.handlers
    }
    fn facts(&self, key: &str) -> Option<CommandFacts> {
        (key == KEY).then(|| CommandFacts::new("Note", "Create"))
    }
    fn unit(&self, _: &Context) -> Rc<Spy> {
        self.spy.units.set(self.spy.units.get() + 1);
        self.spy.clone()
    }
    async fn page(&self, _: &Context, _: PageQuery) -> Result<Page, Refusal> {
        none()
    }
    async fn blob(&self, _: &Context, _: &str, _: &str) -> Result<Blob, Refusal> {
        none()
    }
    async fn revert(&self, _: &Context, _: &str, _: StepRef) -> Result<Applied, Refusal> {
        none()
    }
    async fn changes(&self, _: &Context, _: ChangesQuery) -> Result<ChangePage, Refusal> {
        none()
    }
    fn feed(&self, _: ChangeFeed) {}
}

fn ports() -> Ports {
    Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(OWNER)))
}

fn asked(key: &str) -> Invocation {
    let mut inv = Invocation::default();
    inv.command = key.to_owned();
    inv
}

fn run<F: Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime")
        .block_on(f)
}

fn by_hand() -> Context {
    let who = WhoCaller::Connection {
        system_id: "1000".to_owned(),
        system_name: None,
    };
    Context::from_connection(who, Actor::Person, person(OWNER))
}

/// H9: a context nobody seated gets no stamp - not bare, not over a connection its builder made, not over a seat of OTHER
/// ports, and not after its seat ended. A living seat of the wrapper's own ports does.
#[test]
fn only_a_living_seat_of_the_wrapper_is_stamped() {
    run(async {
        let spy = Rc::new(Spy::default());
        let g = Guarded::handled(Tiny::new(&spy), ports());
        let core = g.core();

        let own_connection = Connection::new();
        let foreign = ports();
        let foreign_seat = foreign
            .seat(&Caller::new("1000", None), None)
            .expect("seat");
        for (what, cx) in [
            ("bare", by_hand()),
            ("own connection", by_hand().over(&own_connection)),
            ("seat of other ports", foreign_seat.context()),
        ] {
            let no = core.apply(&cx, asked(KEY)).await.expect_err(what);
            assert_eq!((no.kind.as_str(), no.status), ("forbidden", 403), "{what}");
            assert_eq!(no.detail, "no-seat", "{what}");
        }
        assert_eq!(spy.ran(), (0, 0), "nothing was stamped, no unit made");

        // The counter-proof: the seat of these ports is stamped, with the person of the connection.
        let seat = g
            .ports()
            .seat(&Caller::new("1000", None), None)
            .expect("seat");
        let kept = seat.context();
        assert!(core.apply(&kept, asked(KEY)).await.is_ok());
        assert_eq!(spy.ran(), (1, 1));

        // The connection ended: the context a module kept is worth nothing.
        drop(seat);
        let no = core.apply(&kept, asked(KEY)).await.expect_err("ended seat");
        assert_eq!(no.detail, "no-seat");
        assert_eq!(spy.ran(), (1, 1));
    });
}

/// H1 + H4: an unknown key is `unknown-command` 404 and makes no unit of work.
#[test]
fn an_unknown_command_makes_no_unit() {
    run(async {
        let spy = Rc::new(Spy::default());
        let g = Guarded::handled(Tiny::new(&spy), ports());
        let seat = g
            .ports()
            .seat(&Caller::new("1000", None), None)
            .expect("seat");
        let no = g
            .core()
            .apply(&seat.context(), asked("note.nowhere"))
            .await
            .expect_err("unknown");
        assert_eq!((no.kind.as_str(), no.status), ("unknown-command", 404));
        assert_eq!(spy.ran(), (0, 0));
    });
}
