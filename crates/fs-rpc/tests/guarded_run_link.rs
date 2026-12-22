//! `Guarded::connect_run_link` and `Run::end` (order M1g, advisor musts L1-L3): the in-process link of a run, made from the run
//! ALONE (no caller anywhere), sharing the run's one budget, refused for good once the run is ended.
//!
//! Pattern: Test (in-process, no socket; a fake `Permits` stands for the store of profiles).
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]

mod guarded_profile_support;
mod guarded_support;
mod typed_support;

use fs_kernel_interfaces::module::{Actor, Initiator};
use fs_kernel_interfaces::object::Object as _;
use fs_kernel_interfaces::owner::fake::person;
use fs_rpc::Caller;
use guarded_profile_support::{guarded, permit, start};
use guarded_support::CREATE;
use guarded_support::client::{ALICE, BOB, invoke, run};

/// The person and the starter of a link are the run's, the actor is a bot, and the module sees the run mark of THIS run.
#[test]
fn the_link_is_the_seat_of_the_run_alone() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let link = g.connect_run_link(&started);
        assert!(!invoke(&link, CREATE, "", &[("text", "hi")]).await.failed);
        let cx = g.core().applied.borrow()[0].clone();
        assert_eq!(*cx.person(), person(ALICE));
        assert_eq!(cx.actor(), Actor::Bot);
        assert_eq!(cx.initiator(), Initiator::Person);
        let mark = cx.run_mark().expect("a run mark");
        assert_eq!(mark.run().id(), started.id());
        assert_eq!(*mark.starter(), person(ALICE));
    });
}

/// A run started for Alice never makes a link of Bob; a run of Bob makes his.
#[test]
fn a_run_of_one_person_never_makes_a_link_of_another() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        for (who, expected) in [("alice", ALICE), ("bob", BOB)] {
            let link = g.connect_run_link(&start(who, "work"));
            assert!(!invoke(&link, CREATE, "", &[("text", "x")]).await.failed);
            let seen = g.core().applied.borrow().last().cloned().expect("seen");
            assert_eq!(*seen.person(), person(expected));
            assert_ne!(
                *seen.person(),
                person(if who == "alice" { BOB } else { ALICE })
            );
        }
    });
}

/// `connect_run` is stamped with the run mark too (the one site that makes a run seat).
#[test]
fn connect_run_stamps_the_run_mark() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let c = g.connect_run(&Caller::new("runalice", None), &started);
        assert!(!invoke(&c, CREATE, "", &[("text", "x")]).await.failed);
        let cx = g.core().applied.borrow()[0].clone();
        assert_eq!(cx.run_mark().expect("a mark").run().id(), started.id());
    });
}

/// L1: an ended run refuses a new link, a new `connect_run`, and every new call on a link that was open.
#[test]
fn an_ended_run_refuses_new_links_and_calls_on_open_ones() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let open = g.connect_run_link(&started);
        let open_run = g.connect_run(&Caller::new("runalice", None), &started);
        assert!(!invoke(&open, CREATE, "", &[("text", "a")]).await.failed);
        started.end();
        let late = invoke(&open, CREATE, "", &[("text", "b")]).await;
        assert_eq!((late.failed, late.status), (true, 403), "{late:?}");
        let late = invoke(&open_run, CREATE, "", &[("text", "b")]).await;
        assert_eq!((late.failed, late.status), (true, 403), "{late:?}");
        let fresh = g.connect_run_link(&started);
        assert_eq!(
            invoke(&fresh, CREATE, "", &[("text", "c")]).await.status,
            403
        );
        let fresh = g.connect_run(&Caller::new("runalice", None), &started);
        assert_eq!(
            invoke(&fresh, CREATE, "", &[("text", "c")]).await.status,
            403
        );
        assert_eq!(
            g.core().applied.borrow().len(),
            1,
            "only the call before the end"
        );
    });
}

/// Two links of one run are ONE budget (the same `Rc<Run>`).
#[test]
fn two_links_of_one_run_share_one_budget() {
    run(async {
        let (g, _) = guarded(&[("two", permit(&[CREATE], 2))]);
        let started = start("alice", "two");
        let (a, b) = (g.connect_run_link(&started), g.connect_run_link(&started));
        assert!(!invoke(&a, CREATE, "", &[("text", "1")]).await.failed);
        assert!(!invoke(&b, CREATE, "", &[("text", "2")]).await.failed);
        for link in [&a, &b] {
            assert_eq!(invoke(link, CREATE, "", &[("text", "3")]).await.status, 403);
        }
        assert_eq!(g.core().applied.borrow().len(), 2);
    });
}
