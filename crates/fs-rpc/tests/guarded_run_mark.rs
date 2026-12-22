//! The run mark the door stamps (order M1g, conditions of the advisors): it changes no answer that exists (`Audience`,
//! `in_person`), a person's own connection never carries one, and a module cannot replace the door's mark on its context.
//!
//! Pattern: Test (a matrix of contexts with and without the stamp; the door rows are in-process, no socket).
#![allow(clippy::field_reassign_with_default, clippy::similar_names)]

mod guarded_profile_support;
mod guarded_support;
mod reach_support;
mod typed_support;

use fs_kernel_interfaces::decision::Decide as _;
use fs_kernel_interfaces::module::{
    Actor, Audience, Caller as WhoCaller, Context, Initiator, RunMark,
};
use fs_kernel_interfaces::object::{CheckedName as _, KindName, ObjectRef, ProfileRef};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_way::Caller;
use guarded_profile_support::{guarded, permit, start};
use guarded_support::CREATE;
use guarded_support::client::{ALICE, BOB, invoke, run};

fn mark() -> RunMark {
    let kind = KindName::parse("Run").expect("a kind");
    RunMark::new(ObjectRef::new(kind, "run-x"), person(ALICE))
}

fn base(actor: Actor) -> Context {
    let who = WhoCaller::Connection {
        system_id: "x".into(),
        system_name: None,
    };
    Context::from_connection(who, actor, person(ALICE))
}

fn all_audiences() -> [Audience; 4] {
    [
        Audience::anyone(),
        Audience::people_in_person(),
        Audience::module_seats(),
        Audience::not_ai(),
    ]
}

/// Every audience and `in_person` answer the same with and without the stamp, for every sort of sender a run can be.
#[test]
fn the_stamp_changes_no_answer() {
    let profile = ProfileRef::named("work").expect("a name");
    let senders = [
        base(Actor::Bot)
            .in_run(profile.clone())
            .started_by(Initiator::Person),
        base(Actor::Bot)
            .in_run(profile.clone())
            .started_by(Initiator::Ai),
        base(Actor::Bot)
            .in_run(profile.clone())
            .started_by(Initiator::Unknown),
        base(Actor::Person)
            .in_run(profile)
            .started_by(Initiator::Person),
    ];
    for bare in senders {
        let stamped = bare.clone().with_run_mark(mark());
        assert!(stamped.run_mark().is_some() && bare.run_mark().is_none());
        assert_eq!(bare.in_person(), stamped.in_person());
        assert_eq!(bare.initiator(), stamped.initiator());
        for audience in all_audiences() {
            assert_eq!(
                audience.decide(&bare).granted().is_some(),
                audience.decide(&stamped).granted().is_some(),
                "{audience:?} for {bare:?}"
            );
        }
    }
}

/// A person's own connection never carries a run mark; a run's connection does, whatever door made it.
#[test]
fn only_a_run_connection_carries_a_mark() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let own = g.connect(&Caller::made_up("alice", None));
        assert!(!invoke(&own, CREATE, "", &[("text", "a")]).await.failed);
        let started = start("alice", "work");
        let via = g.connect_run(&Caller::made_up("runalice", None), &started);
        let link = g.connect_run_link(&started);
        for client in [&via, &link] {
            assert!(!invoke(client, CREATE, "", &[("text", "b")]).await.failed);
        }
        let seen = g.core().applied.borrow().clone();
        assert!(seen[0].run_mark().is_none(), "a person's own connection");
        for cx in &seen[1..] {
            assert!(cx.run_mark().is_some(), "a run connection");
        }
    });
}

/// A module that holds the context it was given cannot put another run or starter on it: the door's mark stays (keep-first).
#[test]
fn a_module_cannot_replace_the_mark_the_door_wrote() {
    run(async {
        let (g, _) = guarded(&[("work", permit(&[CREATE], 10))]);
        let started = start("alice", "work");
        let link = g.connect_run_link(&started);
        assert!(!invoke(&link, CREATE, "", &[("text", "b")]).await.failed);
        let cx = g.core().applied.borrow()[0].clone();
        let other = RunMark::new(
            ObjectRef::new(KindName::parse("Run").expect("a kind"), "forged"),
            person(BOB),
        );
        let forged = cx.clone().with_run_mark(other);
        assert_eq!(forged.run_mark(), cx.run_mark());
        assert_eq!(*forged.run_mark().expect("a mark").starter(), person(ALICE));
    });
}
