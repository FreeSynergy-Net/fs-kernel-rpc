//! Helpers of the tests of step (2b): a fake `Permits`, the ports (a connection id starting with `run` is a bot), the seats.
//!
//! Pattern: Test double (Fake of the port `Permits`) - the store of profiles is a map.
#![allow(dead_code, clippy::field_reassign_with_default, clippy::similar_names)]

use crate::typed_support::keys;
use std::collections::HashMap;
use std::rc::Rc;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Ports, Run};

use crate::guarded_support::client::{ALICE, BOB};
use crate::guarded_support::held::Held;
use crate::guarded_support::{Notes, Rules};

/// Pattern: Test double (Fake) - the permits of the named profiles; a name that is not in the map is unknown.
pub struct FakePermits(HashMap<String, Permit>);

impl Permits for FakePermits {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        let found = self.0.get(profile.name()).cloned();
        Box::pin(std::future::ready(found.ok_or_else(|| {
            fs_kernel_interfaces::module::Refusal::forbidden("unknown-profile")
        })))
    }
}

pub fn profile(name: &str) -> ProfileRef {
    ProfileRef::named(name).expect("a name")
}

pub fn permit(commands: &[&str], steps: u64) -> Permit {
    Permit::of(
        keys(commands.iter().copied()),
        Vec::new(),
        Budget::of([(STEPS, steps), (SECONDS, 3600)]),
    )
    .expect("permit")
}

impl FakePermits {
    pub fn of(permits: &[(&str, Permit)]) -> Self {
        let map = permits.iter().map(|(n, p)| ((*n).to_owned(), p.clone()));
        Self(map.collect())
    }
}

/// A connection whose id starts with `run` is a bot, everything else a person; `alice`/`runalice` are Alice, `runbob` is Bob.
pub fn ports(permits: &[(&str, Permit)]) -> Ports {
    let map = permits
        .iter()
        .map(|(n, p)| ((*n).to_owned(), p.clone()))
        .collect();
    Ports::new(
        |c: &Caller| {
            if c.id().starts_with("run") {
                Actor::Bot
            } else {
                Actor::Person
            }
        },
        |c: &Caller| match c.id() {
            "alice" | "runalice" | "runnobody" => Some(person(ALICE)),
            "bob" | "runbob" => Some(person(BOB)),
            _ => None,
        },
    )
    .with_permits(FakePermits(map))
}

pub fn guarded(permits: &[(&str, Permit)]) -> (Held<Notes>, Rules) {
    let rules = Rules::default();
    (Held::new(Notes::new(rules.clone()), ports(permits)), rules)
}

/// A first run under `name`, started by the person `who` (`alice` or `bob`) at their own seat.
pub fn start(who: &str, name: &str) -> Rc<Run> {
    let starter = ports(&[]);
    let by = starter
        .seat(&Caller::made_up(who, None), None)
        .expect("a person");
    futures::executor::block_on(starter.start_run(
        &by,
        profile(name),
        Frame::new("test", name),
        Utc::from_millis(0),
    ))
    .expect("started")
}

pub fn seat(g: &Held<Notes>, id: &str, name: &str) -> form_source::Client {
    let who = if id == "runbob" { "bob" } else { "alice" };
    g.connect_run(&Caller::made_up(id, None), &start(who, name))
}

pub fn plain(g: &Held<Notes>, id: &str) -> form_source::Client {
    g.connect(&Caller::made_up(id, None))
}
