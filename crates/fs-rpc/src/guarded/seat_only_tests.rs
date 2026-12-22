//! Door rows R1-R7 of the module seat: who may call a seat-only command, asked at step (2b) with the seat the door made.
//!
//! Pattern: Test double (Fake) - ports over a fixed person; the HOST is the test (it hands `Attested` itself, as the starter will),
//! and the permit data `seat.<provider>` is the shipped table. Counter-proof (mutant M2): see the last two tests.

#![allow(clippy::result_large_err, clippy::unnecessary_wraps)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::ProgramName;
use fs_kernel_interfaces::module::{Actor, Claimed, Declaration, Refusal};
use fs_kernel_interfaces::object::{Budget, Frame, Permit, Permits, ProfileRef, Reply};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::{CheckedName as _, ProviderName, Utc};

use super::guarded_support::client::ALICE;
use super::guarded_support::{Notes, Rules};
use super::{Attested, Ports, SeatProfiles};
use crate::typed_support::{facts, key};
use fs_kernel_way::Caller;

const FACTS: &str = "person.facts";
const SEAL: &str = "person.seal";
const PLAIN: &str = "person.plain";

/// The data a called module ships: `group` may call `person.facts`; `other` something else.
const SHIPPED: &str =
    "[group]\ncommands = [\"person.facts\"]\n[other]\ncommands = [\"person.plain\"]\n";

fn declaration() -> Declaration {
    let of = |key| facts(key, "Person", "Read");
    Declaration::of(vec![
        of(FACTS).for_module_seats_only(),
        of(SEAL).for_people_only(),
        of(PLAIN),
    ])
    .expect("a declaration")
}

fn ports() -> Ports {
    let seats = SeatProfiles::from_toml(SHIPPED).expect("seat profiles");
    Ports::new(
        |_: &Caller| Actor::Person,
        super::FixedPerson(person(ALICE)),
    )
    .with_seat_profiles(seats)
}

fn module(name: &str) -> Option<Attested> {
    Some(Attested::Module(ProviderName::parse(name).expect("a name")))
}

fn caller() -> Caller {
    Caller::made_up("1000", None)
}

async fn asked(ports: &Ports, seat: &super::Seat, key: &str) -> Result<(), Refusal> {
    ports
        .clears_declared(seat, &declaration(), key, Utc::from_millis(0))
        .await
}

fn detail(no: Result<(), Refusal>) -> String {
    no.expect_err("refused").detail().to_owned()
}

#[tokio::test(flavor = "current_thread")]
async fn r1_a_connection_without_a_seat_is_refused() {
    let ports = ports();
    let bot = ports.bot_seat(&caller()).expect("a seat");
    assert_eq!(detail(asked(&ports, &bot, FACTS).await), "seat-only");
}

#[tokio::test(flavor = "current_thread")]
async fn r2_a_person_in_person_is_refused() {
    let ports = ports();
    let seat = ports.seat(&caller(), None).expect("a seat");
    assert_eq!(detail(asked(&ports, &seat, FACTS).await), "seat-only");
}

#[tokio::test(flavor = "current_thread")]
async fn r3_a_run_is_refused() {
    let ports = ports();
    let by = ports.seat(&caller(), None).expect("a seat");
    let profile = ProfileRef::named("any").expect("a name");
    let run = ports
        .start_run(&by, profile, Frame::new("w", "i"), Utc::from_millis(0))
        .await
        .expect("a run");
    let seat = ports.seat(&caller(), Some(run)).expect("a run seat");
    assert_eq!(detail(asked(&ports, &seat, FACTS).await), "seat-only");
}

#[tokio::test(flavor = "current_thread")]
async fn r4_a_module_seat_that_is_not_listed_is_refused() {
    let ports = ports();
    let other = ports
        .seat_attested(&caller(), None, module("other"))
        .expect("a seat");
    assert_eq!(
        detail(asked(&ports, &other, FACTS).await),
        "outside-profile"
    );
    // A module that ships nothing for it: a shipped name is never given to the store behind.
    let nobody = ports
        .seat_attested(&caller(), None, module("unlisted"))
        .expect("a seat");
    assert_eq!(
        detail(asked(&ports, &nobody, FACTS).await),
        "outside-profile"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn r5_the_right_module_seat_is_answered() {
    let ports = ports();
    let seat = ports
        .seat_attested(&caller(), None, module("group"))
        .expect("a seat");
    let r = asked(&ports, &seat, FACTS).await;
    assert!(r.is_ok(), "{r:?}");
    // The seat is a bot of nobody, stamped without a run: the shape the audience asks for.
    let cx = seat.context();
    assert_eq!(cx.actor(), Actor::Bot);
    assert!(cx.run().is_none() && !cx.in_person());
    assert_eq!(cx.module_seat().map(|s| s.name().as_str()), Some("group"));
    assert_ne!(cx.person(), &person(ALICE));
    // What the profile does not list stays refused, a listed word of another seat likewise.
    assert_eq!(detail(asked(&ports, &seat, PLAIN).await), "outside-profile");
}

#[tokio::test(flavor = "current_thread")]
async fn r6_a_module_seat_on_a_people_only_command_is_refused() {
    let ports = ports();
    let seat = ports
        .seat_attested(&caller(), None, module("group"))
        .expect("a seat");
    assert_eq!(detail(asked(&ports, &seat, SEAL).await), "human-only");
}

#[tokio::test(flavor = "current_thread")]
async fn r7_no_run_starts_under_a_seat_profile() {
    let ports = ports();
    let by = ports.seat(&caller(), None).expect("a seat");
    let asked = ProfileRef::named("seat.group").expect("a name");
    let no = ports
        .start_run(&by, asked, Frame::new("w", "i"), Utc::from_millis(0))
        .await;
    assert_eq!(
        no.err().map(|r| r.detail().to_owned()).as_deref(),
        Some("reserved-profile")
    );
}

#[tokio::test(flavor = "current_thread")]
async fn no_seat_for_a_run_or_for_a_name_without_a_profile() {
    let ports = ports();
    let by = ports.seat(&caller(), None).expect("a seat");
    let profile = ProfileRef::named("any").expect("a name");
    let run = ports
        .start_run(&by, profile, Frame::new("w", "i"), Utc::from_millis(0))
        .await
        .expect("a run");
    // A module seat that belongs to a run: no seat at all.
    assert!(
        ports
            .seat_attested(&caller(), Some(run), module("group"))
            .is_none()
    );
    // A name that maps to no profile name (upper case): no seat at all, fail closed.
    assert!(
        ports
            .seat_attested(&caller(), None, module("Groups"))
            .is_none()
    );
}

#[tokio::test(flavor = "current_thread")]
async fn m2_the_module_and_the_program_never_come_from_the_wire() {
    let ports = ports();
    let seat = ports.seat(&caller(), None).expect("a seat");
    // The peer says anything about itself (`introduce`): history only, never a seat and never a program.
    seat.introduce(Claimed::new("group", "x", "y"));
    assert!(seat.context().module_seat().is_none());
    assert!(seat.context().program().is_none());
    assert_eq!(detail(asked(&ports, &seat, FACTS).await), "seat-only");
    // What the host attests is the program, and a claim does not change it.
    let name = ProgramName::parse("calendars").expect("a name");
    let host = ports
        .seat_attested(&caller(), None, Some(Attested::Program(name.clone())))
        .expect("a seat");
    host.introduce(Claimed::new("other", "x", "y"));
    assert_eq!(host.context().program(), Some(&name));
    assert!(host.context().module_seat().is_none());
}

/// A store that grants everything, as a person may have written `seat.group` into it.
struct Grants;

impl Permits for Grants {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let keys = [FACTS, SEAL, PLAIN].map(key);
        Box::pin(std::future::ready(Permit::of(
            keys,
            Vec::new(),
            Budget::default(),
        )))
    }
}

#[tokio::test(flavor = "current_thread")]
async fn k1_a_store_that_grants_a_seat_profile_gets_nothing() {
    let none = SeatProfiles::from_toml("").expect("empty data");
    let ports = Ports::new(
        |_: &Caller| Actor::Person,
        super::FixedPerson(person(ALICE)),
    )
    .with_permits(Grants)
    .with_seat_profiles(none);
    let seat = ports
        .seat_attested(&caller(), None, module("group"))
        .expect("a seat");
    assert_eq!(detail(asked(&ports, &seat, FACTS).await), "outside-profile");
    // The default ports have no seat data at all: nobody may call anything.
    let bare = Ports::new(
        |_: &Caller| Actor::Person,
        super::FixedPerson(person(ALICE)),
    )
    .with_permits(Grants);
    let seat = bare
        .seat_attested(&caller(), None, module("group"))
        .expect("a seat");
    assert_eq!(detail(asked(&bare, &seat, FACTS).await), "outside-profile");
}

/// W5 (card 5b): the window of a door that holds a MODULE attestation of its own carries the program the host gave it and no
/// module seat. Counter-proof (mutant, by hand): `window_seat` in `wrapper.rs` asks `seat_attested` with `self.attested.clone()`.
#[tokio::test(flavor = "current_thread")]
async fn w5_the_window_of_a_module_door_is_the_program_and_no_module_seat() {
    let door = super::Guarded::new(Notes::new(Rules::default()), ports())
        .with_attested(module("group").expect("a module"));
    let name = ProgramName::of_installed("calendars").expect("a name");
    let window = door
        .window_seat(&caller(), Attested::Program(name.clone()))
        .expect("a seat");
    assert_eq!(window.context().program(), Some(&name));
    assert!(window.context().module_seat().is_none());
}
