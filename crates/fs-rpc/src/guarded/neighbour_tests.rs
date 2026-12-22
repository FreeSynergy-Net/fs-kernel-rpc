//! The mark of a neighbour seat: only the door makes one, and no run can carry the reserved profile name (C-1 of the person
//! 0.6.3 review).
//!
//! Pattern: Test double (Fake) - ports over a fixed person; a neighbour seat, a person seat, a bot seat and a run seat.

use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Frame, ProfileRef};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::{CheckedName as _, ProviderName, Utc};

use super::guarded_support::client::ALICE;
use super::neighbour::{NEIGHBOUR_READ, NeighbourMark, NeighbourRead};
use super::published::Published;
use crate::{FixedPerson, NoPermits, Ports};
use fs_kernel_way::Caller;

fn ports() -> Ports {
    Ports::new(|_: &Caller| Actor::Person, FixedPerson(person(ALICE)))
        .with_permits(NeighbourRead(NoPermits))
}

#[test]
fn the_mark_is_on_a_neighbour_seat_and_on_no_other() {
    let ports = ports();
    let caller = Caller::made_up("1000", None);
    let holder = ProviderName::parse("group").expect("a name");
    let neighbour = ports
        .neighbour_seat(&caller, &holder, Published::default())
        .expect("a neighbour seat");
    assert!(NeighbourMark::of(&neighbour.context()));
    let person_seat = ports.seat(&caller, None).expect("a seat");
    assert!(!NeighbourMark::of(&person_seat.context()));
    let bot = ports.bot_seat(&caller).expect("a bot seat");
    assert!(
        !NeighbourMark::of(&bot.context()),
        "a bot alone is no neighbour"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn no_run_starts_under_the_reserved_profile() {
    let ports = ports();
    let caller = Caller::made_up("1000", None);
    let by = ports.seat(&caller, None).expect("a seat");
    let reserved = ProfileRef::named(NEIGHBOUR_READ).expect("a name");
    let at = Utc::from_millis(0);
    let no = ports
        .start_run(&by, reserved, Frame::new("w", "i"), at)
        .await;
    assert_eq!(
        no.err().map(|r| r.detail().to_owned()).as_deref(),
        Some("reserved-profile")
    );
    // Any other name is not this rule's business: the store (here none) answers.
    let other = ProfileRef::named("starts").expect("a name");
    let ok = ports.start_run(&by, other, Frame::new("w", "i"), at).await;
    assert!(ok.is_ok());
}

#[tokio::test(flavor = "current_thread")]
async fn a_run_seat_is_no_neighbour() {
    let ports = ports();
    let caller = Caller::made_up("1000", None);
    let by = ports.seat(&caller, None).expect("a seat");
    let run = ports
        .start_run(
            &by,
            ProfileRef::named("starts").expect("a name"),
            Frame::new("w", "i"),
            Utc::from_millis(0),
        )
        .await
        .expect("a run");
    let seat = ports.seat(&caller, Some(run)).expect("a run seat");
    assert!(!NeighbourMark::of(&seat.context()));
}
