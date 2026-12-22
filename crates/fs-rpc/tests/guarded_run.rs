//! `run.start`, child runs, run seats and the living connection of a seat (PR-5, cards S34 and connection-link).
//!
//! Pattern: Test (in-process, no socket; a fake `Permits` stands for the store of profiles).
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]
#![allow(clippy::result_large_err)] // `Refusal` is the contract's own value
mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;
use crate::typed_support::keys;
use fs_kernel_interfaces::module::{Actor, Refusal};
use fs_kernel_interfaces::object::{Budget, DEPTH, Frame, Permit, ProfileRef, SECONDS, STEPS};
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{PerConnection, Ports, Run, START_COMMAND, Seat};
use guarded_profile_support::{guarded, permit, plain, ports, profile, seat, start};
use guarded_support::client::{invoke, run};
use guarded_support::{CREATE, SET, declaration};
use std::{rc::Rc, time::Duration};

fn at() -> Utc {
    Utc::from_millis(0)
}

fn lists(commands: &[&str], steps: u64, depth: u64) -> Permit {
    Permit::of(
        keys(commands.iter().copied()),
        Vec::new(),
        Budget::of([(STEPS, steps), (DEPTH, depth), (SECONDS, 3600)]),
    )
    .expect("permit")
}

fn lives(seconds: Option<u64>) -> Permit {
    let mut limits = vec![(STEPS, 100)];
    limits.extend(seconds.map(|s| (SECONDS, s)));
    Permit::of(keys([CREATE]), Vec::new(), Budget::of(limits)).expect("permit")
}

/// M22: seconds are always counted. An unlisted counter has the limit 0, and so has a listed 0: both end after the first full
/// second. A listed limit holds that long and no longer.
#[test]
fn seconds_are_always_counted() {
    run(async {
        let p = ports(&[
            ("unlisted", lives(None)),
            ("zero", lives(Some(0))),
            ("one", lives(Some(1))),
        ]);
        let [unlisted, zero, one] =
            ["unlisted", "zero", "one"].map(|n| run_seat(&p, &start("alice", n)));
        for seat in [&unlisted, &zero, &one] {
            assert!(
                p.clears_declared(seat, &declaration(), CREATE, at())
                    .await
                    .is_ok()
            );
        }
        std::thread::sleep(Duration::from_millis(1050));
        assert!(
            p.clears_declared(&unlisted, &declaration(), CREATE, at())
                .await
                .is_err()
        );
        assert!(
            p.clears_declared(&zero, &declaration(), CREATE, at())
                .await
                .is_err()
        );
        assert!(
            p.clears_declared(&one, &declaration(), CREATE, at())
                .await
                .is_ok()
        );
        std::thread::sleep(Duration::from_secs(1));
        assert!(
            p.clears_declared(&one, &declaration(), CREATE, at())
                .await
                .is_err()
        );
    });
}

fn run_seat(ports: &Ports, of: &Rc<Run>) -> Seat {
    ports
        .seat(&Caller::made_up("runalice", None), Some(of.clone()))
        .expect("a seat")
}

async fn child(ports: &Ports, of: &Rc<Run>, asked: &str, input: &str) -> Result<Rc<Run>, Refusal> {
    let by = run_seat(ports, of);
    ports
        .start_run(&by, profile(asked), Frame::new("test", input), at())
        .await
}

/// A child gets `own.meet(asked)`: asking for more gives no more.
#[test]
fn a_child_run_gets_the_overlap_and_never_more() {
    run(async {
        let p = ports(&[
            ("parent", lists(&[CREATE, START_COMMAND], 10, 2)),
            ("wide", lists(&[CREATE, SET], 100, 100)),
        ]);
        let kid = child(&p, &start("alice", "parent"), "wide", "a")
            .await
            .expect("a child");
        let seat = run_seat(&p, &kid);
        assert!(
            p.clears_declared(&seat, &declaration(), CREATE, at())
                .await
                .is_ok()
        );
        assert!(
            p.clears_declared(&seat, &declaration(), SET, at())
                .await
                .is_err()
        );
        assert_eq!(seat.context().run(), Some(&profile("wide")));
    });
}

/// Starting children adds no budget: every step of a child is charged to the runs above it too.
#[test]
fn a_child_run_spends_the_budget_of_its_parent() {
    run(async {
        let p = ports(&[
            ("parent", lists(&[CREATE, START_COMMAND], 3, 5)),
            ("wide", lists(&[CREATE], 100, 5)),
        ]);
        let parent = start("alice", "parent");
        // step 1: run.start
        let kid = child(&p, &parent, "wide", "a").await.expect("a child");
        let seat = run_seat(&p, &kid);
        assert!(
            p.clears_declared(&seat, &declaration(), CREATE, at())
                .await
                .is_ok()
        );
        assert!(
            p.clears_declared(&seat, &declaration(), CREATE, at())
                .await
                .is_ok()
        );
        assert!(
            p.clears_declared(&seat, &declaration(), CREATE, at())
                .await
                .is_err()
        );
        let own = run_seat(&p, &parent);
        assert!(
            p.clears_declared(&own, &declaration(), CREATE, at())
                .await
                .is_err()
        );
    });
}

/// The depth of the budget is the limit of `Trail::enter`; the same call is a loop at once. Which of the two stays inside.
#[test]
fn the_depth_of_the_budget_limits_runs_starting_runs() {
    run(async {
        let p = ports(&[
            ("flat", lists(&[START_COMMAND], 10, 1)),
            ("two", lists(&[START_COMMAND], 10, 2)),
        ]);
        let no = child(&p, &start("alice", "flat"), "two", "a").await;
        assert_eq!(no.err().expect("too deep").status().code(), 508);
        let two = start("alice", "two");
        let same = child(&p, &two, "two", "two").await;
        let same = same.err().expect("same call");
        assert_eq!((same.status().code(), same.detail()), (508, ""));
        let kid = child(&p, &two, "two", "a").await.expect("one level");
        assert_eq!(kid.trail().frames().len(), 2);
        let no = child(&p, &kid, "two", "b").await;
        assert_eq!(no.err().expect("too deep").status().code(), 508);
    });
}

/// A bot without a run starts nothing; a run starts nothing unless its permit lists `run.start`; an unknown profile is no child.
#[test]
fn who_may_not_start_a_run() {
    run(async {
        let p = ports(&[
            ("mute", lists(&[CREATE], 10, 5)),
            ("go", lists(&[START_COMMAND], 10, 5)),
        ]);
        let bot = p
            .seat(&Caller::made_up("runalice", None), None)
            .expect("a seat");
        let no = p
            .start_run(&bot, profile("go"), Frame::new("test", "a"), at())
            .await;
        assert!(no.is_err());
        assert!(child(&p, &start("alice", "mute"), "go", "a").await.is_err());
        assert!(
            child(&p, &start("alice", "go"), "ghost", "a")
                .await
                .is_err()
        );
    });
}

/// A seat of a run is a bot even where the system user would be a person, and a run of one person gives another one no seat.
#[test]
fn a_run_seat_is_a_bot_and_belongs_to_its_person() {
    let p = ports(&[]);
    let alices = start("alice", "any");
    let seat = p
        .seat(&Caller::made_up("alice", None), Some(alices.clone()))
        .expect("a seat");
    assert_eq!(seat.context().actor(), Actor::Bot);
    let bob = Caller::made_up("bob", None);
    assert!(p.seat(&bob, Some(alices)).is_none());
}

/// Two connections of the same person are not the same, and a connection that ended does not live.
#[test]
fn every_seat_has_its_own_living_connection() {
    let p = ports(&[]);
    let alice = Caller::made_up("alice", None);
    let (one, two) = (
        p.seat(&alice, None).expect("a seat"),
        p.seat(&alice, None).expect("a seat"),
    );
    let (a, b) = (one.context().link().clone(), two.context().link().clone());
    assert!(a.same(one.context().link()) && !a.same(&b));
    assert!(a.living() && b.living());
    drop(one);
    assert!(!a.living() && b.living());
}

/// The same through the form door: the connection lives as long as the capability, not as long as a context somebody kept.
#[test]
fn the_connection_of_the_form_door_ends_with_it() {
    run(async {
        let (g, _) = guarded(&[]);
        let (one, two) = (plain(&g, "alice"), plain(&g, "alice"));
        for c in [&one, &two, &one] {
            assert!(!invoke(c, CREATE, "", &[("text", "x")]).await.failed);
        }
        let links: Vec<_> = g
            .core()
            .applied
            .borrow()
            .iter()
            .map(|cx| cx.link().clone())
            .collect();
        assert!(links[0].same(&links[2]) && !links[0].same(&links[1]));
        assert!(links[0].living());
        drop(one);
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        assert!(!links[0].living() && links[1].living());
    });
}

/// A module's own contract and the form door share ONE seat: the form door sees the same connection.
#[test]
fn a_seat_given_to_the_form_door_is_the_same_connection() {
    run(async {
        let (g, _) = guarded(&[]);
        let shared = g
            .ports()
            .seat(&Caller::made_up("alice", None), None)
            .map(Rc::new)
            .expect("a seat");
        let form = g.connect_seat(Some(shared.clone()));
        assert!(!invoke(&form, CREATE, "", &[("text", "x")]).await.failed);
        let seen = g.core().applied.borrow()[0].link().clone();
        assert!(seen.same(shared.context().link()));
    });
}

/// S34: every connection of the door of a run is a seat of that run.
#[test]
fn every_connection_of_a_run_door_is_a_run_seat() {
    run(async {
        let (g, _) = guarded(&[("writer", permit(&[CREATE], 1))]);
        let mut door = g.door(start("alice", "writer"));
        let open = |door: &mut fs_rpc::RunDoor<_>| {
            let client = door.bootstrap(&Caller::made_up("alice", None));
            capnp::capability::FromClientHook::new(client.hook)
        };
        let (one, two) = (open(&mut door), open(&mut door));
        assert!(!invoke(&one, CREATE, "", &[("text", "x")]).await.failed);
        // One run, one budget, however many connections.
        assert_eq!(invoke(&two, CREATE, "", &[("text", "x")]).await.status, 403);
        assert_eq!(
            g.core().applied.borrow()[0].run(),
            ProfileRef::named("writer").ok().as_ref()
        );
        assert!(
            !invoke(&seat(&g, "runalice", "writer"), CREATE, "", &[])
                .await
                .failed
        );
    });
}
