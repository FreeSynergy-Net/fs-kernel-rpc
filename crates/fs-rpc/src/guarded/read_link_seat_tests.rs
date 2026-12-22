//! Rows K1, K3-K7 (K1 also asserts the system name of the seat, K2 does not exist) of the read link as a module seat: the seat of a read link is the seat of the module that holds it, made at
//! the one stamp site, decided by its own standing first.
//!
//! Pattern: Test double (Fake) - ports over a fixed person; the data `seat.group` is the shipped table; the host is the test.
//! Counter-proofs (mutants N1-N5, run by hand once, see the report of the change): module seat before standing (N1), a fixed
//! name for the module (N2), no standing on the read seat (N3), a refusal of the standing that falls through (N5).

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{Actor, Caller as WhoCaller, Declaration, Refusal};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_rights::{KindSet, RecordKinds};
use fs_kernel_types::{CheckedName as _, KindName, ProviderName, Utc};

use super::guarded_support::client::ALICE;
use super::neighbour::{NeighbourMark, NeighbourRead};
use super::published::Published;
use super::{Attested, Ports, Seat, SeatProfiles};
use crate::typed_support::{facts, kind};
use crate::{FixedPerson, NoPermits};
use fs_kernel_way::Caller;

const FACTS: &str = "person.facts";
const PLAIN: &str = "person.plain";

/// The data a called module ships: `group` may call `person.facts` and `person.plain`.
const SHIPPED: &str = "[group]\ncommands = [\"person.facts\", \"person.plain\"]\n";

/// Record `n` is a `Note`, anything else an `Extra`.
struct Notes;

impl RecordKinds for Notes {
    fn kind_of(&self, record: &str) -> Option<KindName> {
        Some(kind(if record == "n" { "Note" } else { "Extra" }))
    }
}

fn declaration() -> Declaration {
    let of = |key| facts(key, "Person", "Read");
    Declaration::of(vec![of(FACTS).for_module_seats_only(), of(PLAIN)]).expect("a declaration")
}

fn ports() -> Ports {
    let seats = SeatProfiles::from_toml(SHIPPED).expect("seat profiles");
    Ports::new(|_: &Caller| Actor::Person, FixedPerson(person(ALICE)))
        .with_permits(NeighbourRead(NoPermits))
        .with_seat_profiles(seats)
}

fn holder() -> ProviderName {
    ProviderName::parse("group").expect("a name")
}

fn caller() -> Caller {
    Caller::made_up("1000", Some("reader-own-key".to_owned()))
}

fn read_seat(ports: &Ports, published: Published) -> Seat {
    ports
        .neighbour_seat(&caller(), &holder(), published)
        .expect("a read seat")
}

fn published() -> Published {
    Published::of(KindSet::of([kind("Note")]), Notes)
}

async fn asked(ports: &Ports, seat: &Seat, key: &str) -> Result<(), Refusal> {
    ports
        .clears_declared(seat, &declaration(), key, Utc::from_millis(0))
        .await
}

fn detail(no: Result<(), Refusal>) -> String {
    no.expect_err("refused").detail().to_owned()
}

#[test]
fn k1_the_read_seat_is_the_seat_of_the_holder_and_a_neighbour() {
    let ports = ports();
    let cx = read_seat(&ports, published()).context();
    // K3: the name is the holder's key the root handed in, never the key the connection itself carries.
    assert_eq!(cx.module_seat().map(|s| s.name().as_str()), Some("group"));
    assert_eq!(cx.actor(), Actor::Bot);
    assert!(!cx.in_person());
    assert_ne!(cx.person(), &person(ALICE));
    assert!(NeighbourMark::of(&cx));
    // The system name is the connection's own name, no longer the holder key.
    assert_eq!(
        cx.caller(),
        &WhoCaller::Connection {
            system_id: "1000".to_owned(),
            system_name: Some("reader-own-key".to_owned()),
        }
    );
    // A module seat alone is no neighbour: only the read link carries the reserved run name.
    let alone = ports
        .seat_attested(&caller(), None, Some(Attested::Module(holder())))
        .expect("a seat");
    assert!(!NeighbourMark::of(&alone.context()));
}

#[tokio::test(flavor = "current_thread")]
async fn k4_a_read_link_never_passes_a_seat_only_command() {
    let ports = ports();
    let seat = read_seat(&ports, published());
    // `seat.group` lists it, the seat is a module seat, and still it is refused: it sits in the read run.
    assert_eq!(detail(asked(&ports, &seat, FACTS).await), "seat-only");
}

#[tokio::test(flavor = "current_thread")]
async fn k5_pages_are_read_by_the_link_profile_not_by_the_seat_profile() {
    let ports = ports();
    let seat = read_seat(&ports, published());
    // `form.read` is in `neighbour-read`; `seat.group` does not list it.
    let read = ports.clears(&seat, "form.read", Utc::from_millis(0)).await;
    assert!(read.is_ok(), "{read:?}");
}

#[tokio::test(flavor = "current_thread")]
async fn k5b_a_refusal_of_the_standing_is_final() {
    let ports = ports();
    let seat = read_seat(&ports, published());
    // `person.plain` is listed in `seat.group` but not in `neighbour-read`: the standing decides, alone.
    let no = detail(asked(&ports, &seat, PLAIN).await);
    assert!(no.contains("neighbour-read"), "{no}");
}

#[test]
fn k6_the_read_seat_stays_bound_to_what_is_published() {
    let ports = ports();
    let seat = read_seat(&ports, published());
    assert!(seat.shows("n"));
    assert!(!seat.shows("x"));
}

#[test]
fn k7_a_window_connection_has_no_module_seat() {
    let ports = ports();
    for seat in [ports.seat(&caller(), None), ports.bot_seat(&caller())] {
        let cx = seat.expect("a seat").context();
        assert!(cx.module_seat().is_none());
    }
}
