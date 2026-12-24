//! Rows of the spend-free ask (`Ports::may_declared`): the same refusals as `clears_declared`, and NOTHING charged.
//!
//! Pattern: Test double (Fake) - a store whose permit gives a run `steps` steps, and can be narrowed between two asks.

#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value

use std::cell::Cell;
use std::rc::Rc;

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
const OTHER: &str = "note.other";

/// A store that lets a run do `SET` for `steps` steps; `narrow` makes it list nothing.
struct Steps {
    steps: u64,
    narrowed: Rc<Cell<bool>>,
}

impl Permits for Steps {
    fn permit<'a>(&'a self, _: &'a ProfileRef) -> Reply<'a, Permit> {
        let listed = if self.narrowed.get() {
            Vec::new()
        } else {
            vec![SET]
        };
        let permit = Permit::of(
            keys(listed),
            Vec::new(),
            Budget::of([(STEPS, self.steps), (DEPTH, 5), (SECONDS, 3600)]),
        );
        Box::pin(std::future::ready(permit))
    }
}

fn ports(steps: u64) -> (Ports, Rc<Cell<bool>>) {
    let narrowed = Rc::new(Cell::new(false));
    let store = Steps {
        steps,
        narrowed: narrowed.clone(),
    };
    let ports = Ports::new(|_: &Caller| Actor::Bot, FixedPerson(person(ALICE))).with_permits(store);
    (ports, narrowed)
}

fn declaration() -> Declaration {
    Declaration::of(vec![
        facts(SET, "Note", "Update"),
        facts(OTHER, "Note", "Update"),
    ])
    .expect("a declaration")
}

fn run() -> Rc<Run> {
    let profile = ProfileRef::named("work").expect("a name");
    Run::first_for_test((person(ALICE), Initiator::Person), profile)
}

async fn clears(ports: &Ports, run: &Rc<Run>, key: &str) -> Option<String> {
    let seat = ports.run_link_seat(run).expect("a link seat");
    let asked = ports
        .clears_declared(&seat, &declaration(), key, Utc::from_millis(0))
        .await;
    asked.err().map(|no| no.detail().to_owned())
}

async fn may(ports: &Ports, run: &Rc<Run>, key: &str) -> Option<String> {
    let seat = ports.run_link_seat(run).expect("a link seat");
    let asked = ports
        .may_declared(&seat, &declaration(), key, Utc::from_millis(0))
        .await;
    asked.err().map(|no| no.detail().to_owned())
}

/// `may` N times, then the real calls: the seat is charged exactly once per real call (two steps allowed, two real calls pass).
#[tokio::test(flavor = "current_thread")]
async fn may_many_times_then_start_charges_the_seat_exactly_once() {
    let (ports, _) = ports(2);
    let run = run();
    for _ in 0..10 {
        assert_eq!(may(&ports, &run, SET).await, None);
    }
    assert_eq!(clears(&ports, &run, SET).await, None);
    assert_eq!(clears(&ports, &run, SET).await, None);
    assert!(
        clears(&ports, &run, SET).await.is_some(),
        "a third step is over the budget"
    );
}

/// `may` never spends the budget of an almost-spent run, and says no once the last step is gone (without spending).
#[tokio::test(flavor = "current_thread")]
async fn may_never_spends_the_budget_of_an_almost_spent_run() {
    let (ports, _) = ports(1);
    let run = run();
    for _ in 0..5 {
        assert_eq!(may(&ports, &run, SET).await, None);
    }
    assert_eq!(
        clears(&ports, &run, SET).await,
        None,
        "the one step is still there"
    );
    let after = may(&ports, &run, SET).await;
    assert!(after.is_some(), "the step is spent, `may` says no");
    assert_eq!(
        after,
        may(&ports, &run, SET).await,
        "and says it again, nothing counted"
    );
}

/// The same refusal as `clears`, word by word: outside the profile, and an ended run.
#[tokio::test(flavor = "current_thread")]
async fn may_answers_the_same_refusal_as_clears() {
    let (ports, _) = ports(50);
    let run = run();
    let outside = may(&ports, &run, OTHER).await;
    assert!(outside.is_some());
    assert_eq!(outside, clears(&ports, &run, OTHER).await);
    // An ended run: the seat made before the end says `run-ended` to the spend-free ask, and nothing is charged to say it.
    let seat = ports.run_link_seat(&run).expect("a link seat");
    run.end();
    let said = ports
        .may_declared(&seat, &declaration(), SET, Utc::from_millis(0))
        .await;
    assert_eq!(
        said.err().map(|no| no.detail().to_owned()).as_deref(),
        Some("run-ended")
    );
}

/// The answer is advisory: `may` says yes, the profile narrows, and the real step refuses; a yes carries nothing over.
#[tokio::test(flavor = "current_thread")]
async fn a_yes_of_may_carries_nothing_over_to_the_real_step() {
    let (ports, narrowed) = ports(50);
    let run = run();
    assert_eq!(may(&ports, &run, SET).await, None);
    narrowed.set(true);
    assert!(clears(&ports, &run, SET).await.is_some());
}

/// A person seat without a run is asked the same way, and the answer of `may` equals that of `clears`.
#[tokio::test(flavor = "current_thread")]
async fn a_person_seat_without_a_run_answers_like_clears() {
    let ports = Ports::new(|_: &Caller| Actor::Person, FixedPerson(person(ALICE)));
    let seat = ports
        .seat(&Caller::made_up("1000", None), None)
        .expect("a seat");
    let at = Utc::from_millis(0);
    let may = ports.may_declared(&seat, &declaration(), SET, at).await;
    let real = ports.clears_declared(&seat, &declaration(), SET, at).await;
    assert_eq!(may.is_ok(), real.is_ok());
}
