//! Rows of `Ports::run_link_seat` that need a chain the door cannot start (a first run of an AI seat is refused), and the
//! typed refusal of an ended run.
//!
//! Pattern: Test double (Fake) - a store that gives every profile the same permit; the AI-started run is made by the test seam
//! `Run::first_for_test`.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use fs_kernel_interfaces::module::{Actor, Declaration, Initiator};
use fs_kernel_interfaces::object::{
    Budget, DEPTH, Permit, Permits, ProfileRef, Reply, SECONDS, STEPS,
};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;

use super::guarded_support::client::ALICE;
use super::{FixedPerson, Ports, Run};
use crate::typed_support::{facts, keys};
use fs_kernel_way::Caller;

const SET: &str = "note.set";

struct Everything;

impl Permits for Everything {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let permit = Permit::of(
            keys([SET]),
            Vec::new(),
            Budget::of([(STEPS, 100), (DEPTH, 5), (SECONDS, 3600)]),
        );
        Box::pin(std::future::ready(permit))
    }
}

fn ports() -> Ports {
    Ports::new(|_: &Caller| Actor::Bot, FixedPerson(person(ALICE))).with_permits(Everything)
}

fn declaration() -> Declaration {
    Declaration::of(vec![facts(SET, "Note", "Update").not_for_ai()]).expect("a declaration")
}

fn first(who: Initiator) -> std::rc::Rc<Run> {
    let profile = ProfileRef::named("work").expect("a name");
    Run::first_for_test((person(ALICE), who), profile)
}

async fn detail(ports: &Ports, run: &std::rc::Rc<Run>) -> Option<String> {
    let seat = ports.run_link_seat(run).expect("a link seat");
    let asked = ports
        .clears_declared(&seat, &declaration(), SET, Utc::from_millis(0))
        .await;
    asked.err().map(|no| no.detail().to_owned())
}

/// The link of a run an AI started keeps that audience: stamped `Ai`, and a command not for an AI is refused as for any seat of it.
#[tokio::test(flavor = "current_thread")]
async fn the_link_of_an_ai_started_run_stays_an_ai_audience() {
    let ports = ports();
    let run = first(Initiator::Ai);
    let seat = ports.run_link_seat(&run).expect("a link seat");
    assert_eq!(seat.context().initiator(), Initiator::Ai);
    assert!(detail(&ports, &run).await.is_some());
    let person = first(Initiator::Person);
    assert_eq!(detail(&ports, &person).await, None);
}

/// The link has no caller (so no `narrowToAi` from it), and an ended run says `run-ended` before anything is charged.
#[tokio::test(flavor = "current_thread")]
async fn an_ended_run_says_run_ended_and_its_link_has_no_caller() {
    let ports = ports();
    let run = first(Initiator::Person);
    let seat = ports.run_link_seat(&run).expect("a link seat");
    assert!(seat.caller.is_none());
    run.end();
    let asked = ports
        .clears_declared(&seat, &declaration(), SET, Utc::from_millis(0))
        .await;
    assert_eq!(
        asked.err().map(|no| no.detail().to_owned()).as_deref(),
        Some("run-ended")
    );
    assert!(ports.run_link_seat(&run).is_none());
}
