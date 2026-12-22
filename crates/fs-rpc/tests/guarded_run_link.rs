//! `Guarded::connect_run_link` and `Run::end` (order M1g, advisor musts L1-L3): the in-process link of a run, made from the run
//! ALONE (no caller anywhere), sharing the run's one budget, refused for good once the run is ended.
//!
//! Pattern: Test (in-process, no socket; a fake `Permits` stands for the store of profiles).
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]

mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::module::Value;
use fs_kernel_interfaces::module::{Actor, Initiator};
use fs_kernel_interfaces::object::{Command, Dispatch as _, Object as _};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use fs_rpc::PerConnection as _;
use guarded_profile_support::{guarded, permit, start};
use guarded_support::CREATE;
use guarded_support::client::{ALICE, BOB, invoke, run};
use typed_support::{key, kind};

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
        let c = g.connect_run(&Caller::made_up("runalice", None), &started);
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
        let open_run = g.connect_run(&Caller::made_up("runalice", None), &started);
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
        let fresh = g.connect_run(&Caller::made_up("runalice", None), &started);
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

fn create() -> Command {
    let mut c = Command::new(kind("Note"), "Create", &key(CREATE));
    c.what.args = vec![Value::new("text", "hi")];
    c
}

/// `run_link` answers like `connect_run_link` for the same run: the same seat, so the same stamps (`run R of actor A`).
#[test]
fn run_link_is_the_same_seat_as_the_client_link() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let client = g.connect_run_link(&started);
        assert!(!invoke(&client, CREATE, "", &[("text", "hi")]).await.failed);
        assert!(g.run_link(&started).send(create()).await.is_ok());
        let seen = g.core().applied.borrow().clone();
        assert_eq!(seen.len(), 2);
        let (a, b) = (&seen[0], &seen[1]);
        assert_eq!(a.caller(), b.caller());
        assert_eq!(
            (a.person().clone(), a.actor(), a.initiator()),
            (b.person().clone(), b.actor(), b.initiator())
        );
        assert_eq!(b.run_mark().expect("a mark").run().id(), started.id());
        assert_eq!(b.person().clone(), person(ALICE));
        assert_eq!(b.actor(), Actor::Bot);
    });
}

/// An ended run: `run_link` refuses, and a link obtained BEFORE the end refuses its next call.
#[test]
fn an_ended_run_refuses_run_link_and_its_open_one() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let open = g.run_link(&started);
        assert!(open.send(create()).await.is_ok());
        started.end();
        let late = open.send(create()).await;
        let fresh = g.run_link(&started).send(create()).await;
        let (late, fresh) = (late.expect_err("late"), fresh.expect_err("fresh"));
        assert_eq!(late.detail(), "run-ended");
        // A link of an ended run is the link of no seat at all: the very refusal `connect_run_link` gives.
        let none = g.linked(None).send(create()).await.expect_err("none");
        assert_eq!(fresh.detail(), none.detail());
        assert_eq!(
            g.core().applied.borrow().len(),
            1,
            "only the call before the end"
        );
    });
}

/// A second link is no fresh budget: both share the run's one.
#[test]
fn a_second_run_link_has_no_fresh_budget() {
    run(async {
        let (g, _) = guarded(&[("two", permit(&[CREATE], 2))]);
        let started = start("alice", "two");
        let (a, b) = (g.run_link(&started), g.run_link(&started));
        assert!(a.send(create()).await.is_ok());
        assert!(b.send(create()).await.is_ok());
        assert!(a.send(create()).await.is_err());
        assert!(b.send(create()).await.is_err());
        assert!(g.run_link(&started).send(create()).await.is_err());
        assert_eq!(g.core().applied.borrow().len(), 2);
    });
}

/// The listener path (`PerConnection` of the door and of a run door) never makes a run link: its connections carry the
/// caller the system named, never a `run-link:` origin.
#[test]
fn run_link_is_not_on_the_listener_path() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let mut door = g.door(started.clone());
        let client = door.bootstrap(&Caller::made_up("runalice", None));
        let client = capnp::capability::FromClientHook::new(client.hook);
        assert!(!invoke(&client, CREATE, "", &[("text", "x")]).await.failed);
        let plain = g.connect(&Caller::made_up("alice", None));
        assert!(!invoke(&plain, CREATE, "", &[("text", "y")]).await.failed);
        let seen = g.core().applied.borrow().clone();
        assert_eq!(seen.len(), 2);
        for (cx, id) in seen.iter().zip(["runalice", "alice"]) {
            let shown = format!("{:?}", cx.caller());
            assert!(shown.contains(id), "{shown}");
            assert!(!shown.contains("run-link"), "{shown}");
        }
    });
}
