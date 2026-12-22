//! The people-only rows of the kit (HR0-HR6) over the wrapper.
//!
//! Pattern: Template Method (`run_conformance` is the order of the rows; this plugs the wrapper into `FakeFixture`).
#![allow(dead_code)]

use crate::typed_support::keys;
use fs_kernel_interfaces::module::{Actor, Claimed};
use fs_kernel_interfaces::object::{
    Budget, Frame, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_module::conformance::{Report, run_conformance};
use fs_kernel_module::{FakeCore, FakeFixture, FakeSource, PeopleOnlyCase, Sample};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Ports, REVERT_COMMAND};

use super::client::connect;
use super::held::Held;

const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
/// The command of the fake that is for people only in these rows.
pub const PEOPLE_ONLY: &str = "card.move";
const OPEN: &str = "card.create";

/// A profile that lists exactly these words.
pub struct Undoes(pub Vec<&'static str>);

impl Permits for Undoes {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            keys(self.0.iter().copied()),
            Vec::new(),
            Budget::of([(STEPS, 50), (SECONDS, 3600)]),
        );
        Box::pin(std::future::ready(Ok(permit.expect("a permit"))))
    }
}

fn sample(command: &str) -> Sample {
    let mut all = FakeSource::samples().into_iter();
    all.find(|s| s.command == command).expect("a sample")
}

/// The suite with the case of the rows HR0-HR6: the other seat is a run of the person (the only seat but a person's that
/// the wrapper lets take anything back: a bot without a run has the empty permit).
pub async fn suite(core: FakeCore) -> Report {
    let ports = Ports::new(|_: &Caller| Actor::Person, |_: &Caller| Some(person(OWNER)))
        .with_permits(Undoes(vec![REVERT_COMMAND, OPEN, PEOPLE_ONLY]));
    let mut g = Held::new(core, ports);
    let by = g.ports().seat(&Caller::made_up("alice", None), None);
    let by = by.expect("a seat");
    let profile = ProfileRef::named("undo").expect("a name");
    let started = g
        .ports()
        .start_run(&by, profile, Frame::new("w", "i"), Utc::from_millis(0))
        .await
        .expect("started");
    let other = g.connect_run(&Caller::made_up("alice", None), &started);
    let stranger = by.context().with_claimed(Claimed::new("stranger", "", ""));
    let case = PeopleOnlyCase::new(
        sample(PEOPLE_ONLY),
        sample(OPEN),
        other,
        g.core().clone(),
        by.context(),
    )
    .with_stranger(stranger);
    let fx = FakeFixture::new(connect(&mut g, "alice"))
        .with_second(connect(&mut g, "alice"))
        .with_blob(true)
        .with_people_only(case);
    run_conformance(&fx).await
}
