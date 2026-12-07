//! Helpers of the tests of step (2b): a fake `Permits`, the ports (a connection id starting with `run` is a bot), the seats.
//!
//! Pattern: Test double (Fake of the port `Permits`) - the store of profiles is a map.
#![allow(dead_code, clippy::field_reassign_with_default, clippy::similar_names)]

use std::collections::HashMap;

use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::Actor;
use fs_interfaces::object::{Budget, Permit, Permits, ProfileRef, Reply, STEPS};
use fs_interfaces::owner::fake::person;
use fs_rpc::{Caller, Guarded, Ports};

use crate::guarded_support::client::{ALICE, BOB};
use crate::guarded_support::{Notes, Rules};

/// Pattern: Test double (Fake) - the permits of the named profiles; a name that is not in the map is unknown.
pub struct FakePermits(HashMap<String, Permit>);

impl Permits for FakePermits {
    fn permit<'a>(&'a self, profile: &'a ProfileRef) -> Reply<'a, Permit> {
        let found = self.0.get(profile.name()).cloned();
        Box::pin(std::future::ready(found.ok_or_else(|| {
            fs_interfaces::module::Refusal::forbidden("unknown-profile")
        })))
    }
}

pub fn profile(name: &str) -> ProfileRef {
    ProfileRef::named(name).expect("a name")
}

pub fn permit(commands: &[&str], steps: u64) -> Permit {
    Permit::of(
        commands.iter().copied(),
        Vec::new(),
        Budget::of([(STEPS, steps)]),
    )
    .expect("permit")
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

pub fn guarded(permits: &[(&str, Permit)]) -> (Guarded<Notes>, Rules) {
    let rules = Rules::default();
    (
        Guarded::new(Notes::new(rules.clone()), ports(permits)),
        rules,
    )
}

pub fn seat(g: &Guarded<Notes>, id: &str, name: &str) -> form_source::Client {
    g.connect_run(&Caller::new(id, None), profile(name))
}

pub fn plain(g: &Guarded<Notes>, id: &str) -> form_source::Client {
    g.connect(&Caller::new(id, None))
}
