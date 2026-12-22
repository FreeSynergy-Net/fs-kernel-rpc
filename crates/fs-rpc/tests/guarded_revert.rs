//! `revert` in the door (S-9): profile and rules for `change.revert`, then the command of the change against the
//! declaration of the module that takes it back; what is unknown is refused; the name of the command stays in the door.
//!
//! Pattern: Test Spy - `Notes` answers `command_of` as the test says and counts how often the door came.
#![allow(clippy::unused_async_trait_impl, clippy::result_large_err)]

mod guarded_support;
mod reach_support;
mod typed_support;

use std::sync::atomic::Ordering;

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Frame, ProfileRef};
use fs_kernel_interfaces::owner::fake::person;
use fs_kernel_types::Utc;
use fs_kernel_way::Caller;
use fs_rpc::{Ports, REVERT_COMMAND};
use guarded_support::client::{connect, invoke, run};
use guarded_support::held::Held;
use guarded_support::people_only::Undoes;
use guarded_support::rules::Rules;
use guarded_support::{CREATE, Notes, SEAL, SET};

const OWNER: &str = "urn:uuid:018f3a52-7c1e-7b3a-9d4e-5a6b7c8d9e01";
/// A command key the module names and does not declare.
const GONE: &str = "note.forgotten-word";

/// A wrapper over the notes with one note (it has a secret), every connection `actor`, the rules allow `change.revert`;
/// the run profile lists `change.revert` and the commands the tests take back.
async fn world(actor: Actor) -> (Held<Notes>, Rules) {
    world_listing(actor, vec![REVERT_COMMAND, SET, SEAL]).await
}

/// [`world`] with a run profile that lists `listed`.
async fn world_listing(actor: Actor, listed: Vec<&'static str>) -> (Held<Notes>, Rules) {
    let rules = Rules::default();
    let ports = Ports::new(move |_: &Caller| actor, |_: &Caller| Some(person(OWNER)))
        .with_permits(Undoes(listed));
    let mut g = Held::new(Notes::new(rules.clone()), ports);
    let maker = connect(&mut g, "alice");
    // A bot without a run creates nothing; its world needs no note.
    if actor == Actor::Person {
        let made = invoke(&maker, CREATE, "", &[("text", "t"), ("secret", "s3cr3t")]).await;
        assert!(!made.failed, "{made:?}");
    }
    rules.revert_ok.store(true, Ordering::SeqCst);
    (g, rules)
}

/// A connection of a run the person started.
async fn of_run(g: &Held<Notes>) -> form_source::Client {
    let by = g.ports().seat(&Caller::made_up("alice", None), None);
    let started = g
        .ports()
        .start_run(
            &by.expect("a seat"),
            ProfileRef::named("undo").expect("a name"),
            Frame::new("w", "i"),
            Utc::from_millis(0),
        )
        .await
        .expect("started");
    g.connect_run(&Caller::made_up("alice", None), &started)
}

/// Everything a caller can read of the answer of a `revert`.
#[derive(Debug)]
struct Answered {
    failed: bool,
    status: u16,
    kind: String,
    detail: String,
    whole: String,
}

async fn revert(c: &form_source::Client) -> Answered {
    let mut req = c.revert_request();
    req.get().init_change().set_lo(1);
    let r = req.send().promise.await.expect("answered");
    let a = r.get().unwrap();
    let p = a.get_problem().unwrap();
    let text = |t: capnp::Result<capnp::text::Reader<'_>>| t.unwrap().to_string().unwrap();
    Answered {
        failed: a.get_failed(),
        status: p.get_status(),
        kind: text(p.get_type()),
        detail: text(p.get_detail()),
        whole: format!("{a:?}"),
    }
}

/// (asked `command_of`, ran `revert`)
fn came(g: &Held<Notes>) -> (u32, u32) {
    (g.core().undo.asked.get(), g.core().undo.reverted.get())
}

/// The rules first: a refused `change.revert` reaches neither the lookup nor the module.
#[test]
fn the_rules_are_asked_before_the_lookup() {
    run(async {
        let (mut g, rules) = world(Actor::Person).await;
        rules.revert_ok.store(false, Ordering::SeqCst);
        let no = revert(&connect(&mut g, "alice")).await;
        assert_eq!((no.status, no.detail.as_str()), (403, "no-revert"));
        assert_eq!(came(&g), (0, 0));
    });
}

/// A bot without a run is stopped by the empty permit, before the lookup.
#[test]
fn a_bot_without_a_run_reaches_no_lookup() {
    run(async {
        let (mut g, _) = world(Actor::Bot).await;
        let no = revert(&connect(&mut g, "alice")).await;
        assert_eq!((no.failed, no.status), (true, 403), "{no:?}");
        assert_eq!(came(&g), (0, 0));
    });
}

/// A change the module names no command for is refused for the person too.
#[test]
fn a_change_without_a_command_is_taken_back_by_nobody() {
    run(async {
        let (mut g, _) = world(Actor::Person).await;
        g.core().undo.made_by.replace(None);
        for c in [connect(&mut g, "alice"), of_run(&g).await] {
            let no = revert(&c).await;
            assert_eq!(
                (no.status, no.kind.as_str()),
                (404, "form-source-unknown-change"),
                "{no:?}"
            );
        }
        assert_eq!(came(&g), (2, 0));
    });
}

/// A command that is not declared any more: refused, and its name is in no part of the answer.
#[test]
fn an_unknown_command_is_refused_and_not_named() {
    run(async {
        let (mut g, _) = world(Actor::Person).await;
        g.core().undo.made_by.replace(Some(GONE.to_owned()));
        let no = revert(&connect(&mut g, "alice")).await;
        assert_eq!(
            (no.status, no.kind.as_str()),
            (422, "form-source-not-revertible"),
            "{no:?}"
        );
        assert!(!no.whole.contains(GONE), "{no:?}");
        assert_eq!(came(&g), (1, 0));
    });
}

/// A command for people only: the run is refused, the person is not; neither answer names the command.
#[test]
fn a_people_only_command_is_for_the_person_and_stays_unnamed() {
    run(async {
        let (mut g, _) = world(Actor::Person).await;
        g.core().undo.made_by.replace(Some(SEAL.to_owned()));
        let no = revert(&of_run(&g).await).await;
        assert_eq!((no.status, no.detail.as_str()), (403, "human-only"));
        assert!(!no.whole.contains(SEAL), "{no:?}");
        assert_eq!(came(&g), (1, 0));
        let done = revert(&connect(&mut g, "alice")).await;
        assert!(!done.failed, "{done:?}");
        assert!(!done.whole.contains(SEAL), "{done:?}");
        assert_eq!(came(&g), (2, 1));
    });
}

/// The control: the same run takes back a command that is not for people only.
#[test]
fn a_run_takes_back_an_open_command() {
    run(async {
        let (g, _) = world(Actor::Person).await;
        let done = revert(&of_run(&g).await).await;
        assert!(!done.failed, "{done:?}");
        assert!(!done.whole.contains(SET), "{done:?}");
        assert_eq!(came(&g), (1, 1));
    });
}

/// A lookup that fails takes nothing back, and its conflict is screened like one of `revert`.
#[test]
fn a_failed_lookup_takes_nothing_back_and_is_screened() {
    run(async {
        let (mut g, rules) = world(Actor::Person).await;
        g.core().undo.lookup_fails.set(true);
        // The record of the conflict is not heard of: its origin must not leave.
        rules.unreadable.lock().unwrap().push("note-1".into());
        let c = connect(&mut g, "alice");
        let mut req = c.revert_request();
        req.get().init_change().set_lo(1);
        let r = req.send().promise.await.expect("answered");
        let a = r.get().unwrap();
        assert!(a.get_failed());
        let by = a.get_conflict().unwrap().get_by().unwrap();
        let origin = by.get_origin().unwrap();
        assert_eq!(origin.get_program().unwrap().to_string().unwrap(), "");
        assert_eq!(came(&g), (1, 0));
    });
}

/// The profile is asked about the command of the change too: a run that may revert but may not do that command takes
/// nothing back, and the answer does not name it. The person is not narrowed.
#[test]
fn a_run_takes_back_only_what_its_profile_lists() {
    run(async {
        let (mut g, _) = world_listing(Actor::Person, vec![REVERT_COMMAND]).await;
        let no = revert(&of_run(&g).await).await;
        assert_eq!((no.failed, no.status), (true, 403), "{no:?}");
        assert!(no.detail.starts_with("outside profile"), "{no:?}");
        assert!(!no.whole.contains(SET), "{no:?}");
        assert_eq!(came(&g), (1, 0));
        let done = revert(&connect(&mut g, "alice")).await;
        assert!(!done.failed, "{done:?}");
    });
}

/// A run pays two steps for one `revert`: `change.revert` and the command it undoes. The 50 steps of the profile are 25
/// reverts.
#[test]
fn a_revert_costs_a_run_two_steps() {
    run(async {
        let (g, _) = world(Actor::Person).await;
        let c = of_run(&g).await;
        for n in 0..25 {
            let done = revert(&c).await;
            assert!(!done.failed, "{n}: {done:?}");
        }
        let no = revert(&c).await;
        assert_eq!((no.failed, no.status), (true, 403), "{no:?}");
    });
}
